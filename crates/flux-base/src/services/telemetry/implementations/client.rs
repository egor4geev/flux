use super::super::{
    AgentProvider, BlockReason, Client, EnvironmentUpdate, ErrorReason, Event, EventValue, Metric,
    TelemetryMode, TelemetrySink, TelemetryStatus, ThemeMode, UiLocale,
};
use super::{delivery, queue};
use crate::settings::{self, Settings};
use gpui::App;
use std::{
    path::PathBuf,
    sync::{
        Arc, OnceLock,
        atomic::{AtomicBool, AtomicU64, Ordering},
        mpsc::{self, Receiver, RecvTimeoutError},
    },
    time::{Duration, Instant},
};

static CLIENT: OnceLock<Client> = OnceLock::new();
static PURGE: AtomicBool = AtomicBool::new(false);
static QUITTING: AtomicBool = AtomicBool::new(false);
static LAST: AtomicU64 = AtomicU64::new(0);

impl TelemetrySink for Client {
    fn record(&self, kind: Metric) {
        self.record_event(Event {
            at: queue::now(),
            kind,
            value: None,
            provider: None,
            reason: None,
            adapter: None,
        });
    }
}

impl Client {
    fn record_event(&self, event: Event) {
        if self.enabled.load(Ordering::Acquire) {
            let _ = self.tx.try_send(Some(event));
        }
    }
}

pub fn record(kind: Metric) {
    if let Some(c) = CLIENT.get() {
        c.record(kind)
    }
}

pub fn record_event(event: Event) {
    if let Some(c) = CLIENT.get() {
        c.record_event(event);
    }
}

pub fn record_value(kind: Metric, value: EventValue) {
    record_event(Event {
        at: queue::now(),
        kind,
        value: Some(value),
        provider: None,
        reason: None,
        adapter: None,
    });
}

pub fn record_cli_error(provider: AgentProvider, reason: ErrorReason) {
    record_event(Event {
        at: queue::now(),
        kind: Metric::CliError,
        value: None,
        provider: Some(provider),
        reason: Some(reason),
        adapter: None,
    });
}

pub fn record_crash(reason: ErrorReason) {
    record_event(Event {
        at: queue::now(),
        kind: Metric::Crash,
        value: None,
        provider: None,
        reason: Some(reason),
        adapter: None,
    });
}

pub fn record_milestone(kind: Metric) {
    record(kind);
}

pub fn update_environment(_update: EnvironmentUpdate) {}

pub fn update_system_ui(
    _locale: UiLocale,
    _scale_pct: u16,
    _theme_mode: ThemeMode,
    _display_scale_x100: u16,
    _monitors: u8,
) {
}

pub fn is_release_telemetry_compiled() -> bool {
    option_env!("FLUX_TELEMETRY_RELEASE_URL").is_some_and(|url| !url.trim().is_empty())
        && !cfg!(debug_assertions)
        && !cfg!(feature = "scenario")
        && !cfg!(test)
}

pub fn default_share_usage() -> bool {
    is_release_telemetry_compiled()
}

/// Formats a UUID v4 install ID into the short copyable label `flx-xxxx-xxxx`.
pub fn short_install_id(id: &str) -> String {
    let hex: String = id
        .chars()
        .filter(|c| c.is_ascii_hexdigit())
        .take(8)
        .collect::<String>()
        .to_ascii_lowercase();
    if hex.len() == 8 {
        format!("flx-{}-{}", &hex[..4], &hex[4..8])
    } else {
        format!("flx-{hex}")
    }
}

pub fn install_id(cx: &App) -> Option<String> {
    let path = settings::file_path(cx)?.with_file_name("telemetry-id");
    std::fs::read_to_string(path)
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| uuid::Uuid::parse_str(s).is_ok_and(|u| u.get_version_num() == 4))
}

pub fn reset_install_id(cx: &mut App) -> Option<String> {
    let path = settings::file_path(cx)?.with_file_name("telemetry-id");
    let fresh = uuid::Uuid::new_v4().to_string();
    let _ = std::fs::write(&path, &fresh);
    Some(fresh)
}

pub fn last_sent_json(cx: &App) -> Option<String> {
    let path = settings::file_path(cx)?.with_file_name("telemetry-last-sent.json");
    std::fs::read_to_string(path)
        .ok()
        .filter(|s| !s.trim().is_empty())
}

pub fn status(cx: &App) -> TelemetryStatus {
    let id = install_id(cx);
    let short_id = id.as_deref().map(short_install_id);
    let last_json = last_sent_json(cx);
    let last_bytes = last_json.as_ref().map(String::len);
    let has_override = std::env::var("FLUX_TELEMETRY_URL")
        .ok()
        .and_then(|v| delivery::endpoint(&v))
        .is_some();
    let compiled = is_release_telemetry_compiled();
    let (mode, block_reason) = if !compiled && !has_override {
        let reason = if cfg!(feature = "scenario") {
            BlockReason::ScenarioMode
        } else if cfg!(debug_assertions) {
            BlockReason::DebugBuild
        } else {
            BlockReason::NoReleaseUrl
        };
        (TelemetryMode::DevBlocked, Some(reason))
    } else if settings::share_usage(cx) {
        (TelemetryMode::Active, None)
    } else {
        (TelemetryMode::Disabled, None)
    };
    TelemetryStatus {
        mode,
        channel: None,
        install_id: id,
        short_install_id: short_id,
        last_sent_at: None,
        last_sent_bytes: last_bytes,
        last_sent_json: last_json,
        block_reason,
    }
}

pub fn activity(kind: Metric) {
    if CLIENT
        .get()
        .is_none_or(|c| !c.enabled.load(Ordering::Acquire))
    {
        return;
    }
    let t = queue::now();
    let last = LAST.load(Ordering::Relaxed);
    if t.saturating_sub(last) >= 60
        && LAST
            .compare_exchange(last, t, Ordering::Relaxed, Ordering::Relaxed)
            .is_ok()
    {
        record(kind);
    }
}

pub fn init(cx: &mut App) {
    let Some(path) = settings::file_path(cx).map(|p| p.with_file_name("usage-buffer.json")) else {
        return;
    };
    let Some(url) = std::env::var("FLUX_TELEMETRY_URL")
        .ok()
        .and_then(|v| delivery::endpoint(&v))
    else {
        let mut previous = settings::share_usage(cx);
        if !previous {
            purge(path.clone(), cx);
        }
        cx.observe_global::<Settings>(move |cx| {
            let on = settings::share_usage(cx);
            if previous && !on {
                purge(path.clone(), cx)
            }
            previous = on;
        })
        .detach();
        return;
    };
    let enabled = Arc::new(AtomicBool::new(settings::share_usage(cx)));
    let (tx, rx) = mpsc::sync_channel(512);
    let (quit, done) = mpsc::channel();
    if CLIENT
        .set(Client {
            enabled: enabled.clone(),
            tx,
        })
        .is_err()
    {
        return;
    }
    let _ = std::thread::Builder::new()
        .name("usage-counters".into())
        .spawn(move || {
            worker(path, url, enabled, rx);
            let _ = quit.send(());
        });
    cx.observe_global::<Settings>(|cx| {
        if let Some(client) = CLIENT.get()
            && client
                .enabled
                .swap(settings::share_usage(cx), Ordering::AcqRel)
            && !settings::share_usage(cx)
        {
            PURGE.store(true, Ordering::Release);
            let _ = client.tx.try_send(None);
        }
    })
    .detach();
    let mut receiver = Some(done);
    cx.on_app_quit(move |cx| {
        QUITTING.store(true, Ordering::Release);
        let rx = receiver.take();
        cx.background_executor().spawn(async move {
            if let (Some(client), Some(rx)) = (CLIENT.get(), rx) {
                let _ = client.tx.try_send(None);
                let _ = rx.recv_timeout(Duration::from_secs(3));
            }
        })
    })
    .detach();
}
fn purge(path: PathBuf, cx: &App) {
    cx.background_executor()
        .spawn(async move {
            let _ = std::fs::remove_file(path);
        })
        .detach();
}
fn worker(path: PathBuf, url: String, enabled: Arc<AtomicBool>, rx: Receiver<Option<Event>>) {
    let mut data = None;
    let mut events = Vec::new();
    let mut next = Instant::now() + Duration::from_secs(120);
    if !enabled.load(Ordering::Acquire) {
        let _ = std::fs::remove_file(&path);
    }
    loop {
        let msg = rx.recv_timeout(next.saturating_duration_since(Instant::now()));
        let closing = matches!(msg, Err(RecvTimeoutError::Disconnected))
            || (QUITTING.load(Ordering::Acquire) && !matches!(msg, Ok(Some(_))));
        if PURGE.swap(false, Ordering::AcqRel) {
            events.clear();
            data = None;
            let _ = std::fs::remove_file(&path);
            while rx.try_recv().is_ok() {}
            if QUITTING.load(Ordering::Acquire) {
                break;
            }
            continue;
        }
        if !enabled.load(Ordering::Acquire) {
            events.clear();
            data = None;
            let _ = std::fs::remove_file(&path);
            next = Instant::now() + Duration::from_secs(120);
            if closing {
                break;
            }
            continue;
        }
        if let Ok(Some(event)) = msg {
            events.push(event)
        }
        if !closing
            && Instant::now() < next
            && (events.len() < 128 || QUITTING.load(Ordering::Acquire))
        {
            continue;
        }
        let (id, queue) = data.get_or_insert_with(|| queue::load(&path));
        queue::flush(&path, &url, *id, queue, &mut events, &enabled, closing);
        next = Instant::now() + Duration::from_secs(120);
        if closing {
            break;
        }
    }
}
