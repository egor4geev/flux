use super::super::enums::command::Command;
use super::super::{
    AgentProvider, BlockReason, Client, DebugAdapterKind, ErrorReason, Event, EventValue, Metric,
    TelemetryMode, TelemetrySink, TelemetryStatus,
};
use super::{guard, profile, queue, storage};
use crate::settings::{self, Settings};
use gpui::App;
pub use profile::{update_environment, update_system_ui};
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
static EPOCH: AtomicU64 = AtomicU64::new(0);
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
        let generation = EPOCH.load(Ordering::Acquire);
        if self.enabled.load(Ordering::Acquire) {
            let _ = self.tx.try_send(Command::Event(generation, event));
        }
    }
}

pub fn record(kind: Metric) {
    if kind == Metric::UpdateApplied {
        profile::UPDATED.store(true, Ordering::Release);
        if let Some(client) = CLIENT.get() {
            let _ = client.tx.try_send(Command::Wake);
        }
    }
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

/// One debugging session, `kind` says whose: with which debugger and for how long.
pub fn record_debug(kind: Metric, adapter: DebugAdapterKind, value: EventValue) {
    record_event(Event {
        at: queue::now(),
        kind,
        value: Some(value),
        provider: None,
        reason: None,
        adapter: Some(adapter),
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
    if storage::milestone(kind) {
        record(kind)
    }
}
pub fn is_release_telemetry_compiled() -> bool {
    guard::release().is_some()
}
pub fn default_share_usage() -> bool {
    if !is_release_telemetry_compiled() {
        return false;
    }
    let path = flux_platform::paths::home().map(|home| {
        flux_platform::paths::support_dir_in(std::path::Path::new(&home)).join("settings.json")
    });
    guard::target(path.as_deref()).is_ok_and(|s| s.starts_with("https://"))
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

pub fn install_id(_: &App) -> Option<String> {
    storage::CACHE.lock().ok()?.0.map(|id| id.to_string())
}
pub fn last_sent_json(_: &App) -> Option<String> {
    storage::CACHE.lock().ok()?.2.clone()
}
pub fn reset_install_id(cx: &mut App) -> Option<String> {
    let path = settings::file_path(cx)?.with_file_name("usage-buffer.json");
    let fresh = uuid::Uuid::new_v4();
    *storage::CACHE.lock().ok()? = (Some(fresh), None, None);
    EPOCH.fetch_add(1, Ordering::AcqRel);
    if let Some(client) = CLIENT.get() {
        let _ = client.tx.try_send(Command::Wake);
    } else {
        cx.background_executor()
            .spawn(async move {
                let _disk = storage::DISK.lock().unwrap_or_else(|e| e.into_inner());
                if storage::CACHE.lock().is_ok_and(|c| c.0 == Some(fresh)) {
                    storage::reset(&path, fresh);
                }
            })
            .detach();
    }
    Some(fresh.to_string())
}
pub fn status(cx: &App) -> TelemetryStatus {
    let (id, at, json) = storage::CACHE
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone();
    let target = guard::target(settings::file_path(cx).as_deref());
    let mode = match target {
        Err(BlockReason::DebugBuild | BlockReason::NoReleaseUrl) => TelemetryMode::DevBlocked,
        Err(_) => TelemetryMode::SandboxBlocked,
        Ok(_) if settings::share_usage(cx) => TelemetryMode::Active,
        Ok(_) => TelemetryMode::Disabled,
    };
    let id = id.map(|v| v.to_string());
    TelemetryStatus {
        mode,
        channel: target.is_ok().then(guard::channel),
        short_install_id: id.as_deref().map(short_install_id),
        install_id: id,
        last_sent_at: at,
        last_sent_bytes: json.as_ref().map(String::len),
        last_sent_json: json,
        block_reason: target.err(),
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

fn start_session(started: &mut bool, record: impl Fn(Metric)) {
    if std::mem::replace(started, true) {
        return;
    }
    record(Metric::AppFirstLaunch);
    record(Metric::SessionStart);
}
fn init_blocked(cx: &mut App, path: PathBuf, first_run: bool) {
    let off = !settings::share_usage(cx);
    let file = path.clone();
    cx.background_executor()
        .spawn(async move {
            let _disk = storage::DISK.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(id) = storage::startup_identity(&file, first_run) {
                storage::load_cache(&file, id);
                if off {
                    let _ = std::fs::remove_file(file);
                }
            }
        })
        .detach();
    let mut previous = !off;
    cx.observe_global::<Settings>(move |cx| {
        let on = settings::share_usage(cx);
        if previous && !on {
            let file = path.clone();
            cx.background_executor()
                .spawn(async move {
                    let _ = std::fs::remove_file(file);
                })
                .detach();
        }
        previous = on;
    })
    .detach();
}

pub fn init(cx: &mut App) {
    let Some(path) = settings::file_path(cx).map(|p| p.with_file_name("usage-buffer.json")) else {
        return;
    };
    let first_run = settings::first_run();
    let Ok(url) = guard::target(Some(&path)) else {
        init_blocked(cx, path, first_run);
        return;
    };
    let start = Instant::now();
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
            worker(path, url, enabled, rx, first_run);
            let _ = quit.send(());
        });
    profile::sync_proxy(cx.global::<Settings>());
    let mut started = false;
    if settings::share_usage(cx) {
        start_session(&mut started, record);
    }
    cx.observe_global::<Settings>(move |cx| {
        profile::sync_proxy(cx.global::<Settings>());
        if let Some(client) = CLIENT.get() {
            let on = settings::share_usage(cx);
            if client.enabled.swap(on, Ordering::AcqRel) != on {
                if on {
                    start_session(&mut started, record);
                } else {
                    EPOCH.fetch_add(1, Ordering::AcqRel);
                }
                let _ = client.tx.try_send(Command::Wake);
            }
        }
    })
    .detach();
    let mut receiver = Some(done);
    cx.on_app_quit(move |cx| {
        use EventValue::*;
        record_value(
            Metric::SessionDurationBucket,
            match start.elapsed().as_secs() {
                0..=59 => SessionLt1m,
                60..=299 => Session1To5m,
                300..=1199 => Session5To20m,
                1200..=3599 => Session20To60m,
                3600..=10800 => Session1To3h,
                _ => SessionGt3h,
            },
        );
        if let Some(value) = profile::peak() {
            record_value(Metric::PeakRamBucket, value)
        }

        let rx = receiver.take();
        cx.background_executor().spawn(async move {
            if let (Some(client), Some(rx)) = (CLIENT.get(), rx) {
                let _ = client.tx.send(Command::Quit);
                let _ = rx.recv_timeout(Duration::from_secs(6));
            }
        })
    })
    .detach();
}

pub(super) fn current(epoch: u64) -> bool {
    epoch == EPOCH.load(Ordering::Acquire)
}
fn queued_milestones(
    path: &std::path::Path,
    id: uuid::Uuid,
    batches: &[super::super::Batch],
) -> std::collections::HashSet<Metric> {
    let mut seen = storage::milestones(path, id);
    seen.extend(
        batches
            .iter()
            .flat_map(|b| &b.events)
            .map(|event| event.kind)
            .filter(|kind| storage::milestone(*kind)),
    );
    seen
}

fn append_events(
    events: &mut Vec<Event>,
    pending: &mut Vec<Metric>,
    seen: &mut std::collections::HashSet<Metric>,
    incoming: Option<Event>,
) -> bool {
    let mut checkpoint = false;
    for kind in pending.drain(..) {
        if seen.insert(kind) {
            events.push(Event {
                kind,
                at: queue::now(),
                value: None,
                reason: None,
                adapter: None,
                provider: None,
            });
            checkpoint = true;
        }
    }
    if let Some(event) = incoming {
        if !storage::milestone(event.kind) {
            events.push(event)
        } else if seen.insert(event.kind) {
            events.push(event);
            checkpoint = true;
        }
    }
    checkpoint
}

fn worker(
    path: PathBuf,
    url: String,
    enabled: Arc<AtomicBool>,
    rx: Receiver<Command>,
    first_run: bool,
) {
    let Some(mut id) = storage::startup_identity(&path, first_run) else {
        return;
    };
    storage::load_cache(&path, id);
    let mut epoch = 0;
    let mut identity_epoch = 0;
    let mut events = Vec::new();
    let mut batches = queue::load(&path, id, &url);
    let mut seen = queued_milestones(&path, id, &batches);
    let version = env!("CARGO_PKG_VERSION");
    let mut updated = profile::updated(&path, version, profile::UPDATED.load(Ordering::Acquire));
    if updated {
        profile::UPDATED.store(true, Ordering::Release);
    }
    let mut pending = Vec::new();
    if !enabled.load(Ordering::Acquire) {
        batches.clear();
        seen = storage::milestones(&path, id);
        let _ = std::fs::remove_file(&path);
    }
    let interval = Duration::from_secs(120);
    let mut next = Instant::now() + interval;
    loop {
        let msg = rx.recv_timeout(next.saturating_duration_since(Instant::now()));
        let closing = matches!(msg, Err(RecvTimeoutError::Disconnected) | Ok(Command::Quit));
        if !updated && profile::UPDATED.load(Ordering::Acquire) {
            updated = profile::updated(&path, version, true);
        }
        if !current(epoch) {
            epoch = EPOCH.load(Ordering::Acquire);
            // Erase the buffer on opt-out. Only remember which one-time milestones
            // were reached while enabled, in memory, until re-enabled or quit.
            let delivered = storage::milestones(&path, id);
            pending.extend(seen.difference(&delivered).copied());
            seen = delivered;
            events.clear();
            batches.clear();
            let _ = std::fs::remove_file(&path);
            if let Some(new) = storage::CACHE.lock().ok().and_then(|c| c.0)
                && new != id
            {
                if !storage::reset(&path, new) {
                    return;
                }
                id = new;
                identity_epoch = epoch;
                seen.clear();
                pending.clear();
            }
        }
        let on = enabled.load(Ordering::Acquire);
        let incoming = match msg {
            Ok(Command::Event(g, event)) if g == epoch && on => Some(event),
            Ok(Command::Event(g, event))
                if g >= identity_epoch && storage::milestone(event.kind) =>
            {
                pending.push(event.kind);
                None
            }
            _ => None,
        };
        if !on {
            if closing {
                break;
            }
            next = Instant::now() + interval;
            continue;
        }
        if append_events(&mut events, &mut pending, &mut seen, incoming) {
            queue::store(&path, id, &url, &mut batches.clone(), &mut events.clone());
        }
        if !closing && Instant::now() < next && events.len() < 128 {
            continue;
        }
        queue::store(&path, id, &url, &mut batches, &mut events);
        queue::deliver(&path, id, &url, &mut batches, &enabled, epoch, closing);
        seen = queued_milestones(&path, id, &batches);
        next = Instant::now() + interval;
        if closing {
            break;
        }
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use std::{
        fs,
        io::{BufRead, BufReader, Read, Write},
        net::TcpListener,
    };
    use uuid::Uuid;
    /// The packet that came, answered with `status`.
    pub(in crate::services::telemetry::implementations) fn receive(
        listener: TcpListener,
        status: &str,
    ) -> anyhow::Result<String> {
        let (mut socket, _) = listener.accept()?;
        socket.set_read_timeout(Some(Duration::from_secs(5)))?;
        let mut reader = BufReader::new(&socket);
        let mut headers = String::new();
        while !headers.ends_with("\r\n\r\n") {
            anyhow::ensure!(reader.read_line(&mut headers)? > 0)
        }
        let headers = headers.to_ascii_lowercase();
        assert!(headers.starts_with("post /v1/events "));
        assert!(headers.contains("content-type: application/json"));
        assert!(headers.contains("content-encoding: gzip"));
        let len: usize = headers
            .lines()
            .find_map(|s| s.strip_prefix("content-length: "))
            .ok_or_else(|| anyhow::anyhow!("no length"))?
            .parse()?;
        assert!(len <= 65536);
        let mut body = vec![0; len];
        reader.read_exact(&mut body)?;
        let mut json = String::new();
        flate2::read::GzDecoder::new(body.as_slice()).read_to_string(&mut json)?;
        write!(
            socket,
            "HTTP/1.1 {status}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
        )?;
        Ok(json)
    }

    #[test]
    fn loopback_milestones_cache_and_redirects() -> anyhow::Result<()> {
        let _lock = WORKER_TEST.lock().unwrap_or_else(|e| e.into_inner());
        *storage::CACHE.lock().unwrap_or_else(|e| e.into_inner()) = (None, None, None);
        let dir = std::env::temp_dir().join(Uuid::new_v4().to_string());
        let path = dir.join("usage-buffer.json");
        let id = storage::identity(&path).ok_or_else(|| anyhow::anyhow!("id"))?;
        let listener = TcpListener::bind("127.0.0.1:0")?;
        let url = format!("http://{}/v1/events", listener.local_addr()?);
        let server = std::thread::spawn(move || receive(listener, "204 No Content"));
        let (tx, rx) = mpsc::sync_channel(4);
        let enabled = Arc::new(AtomicBool::new(true));
        let c = Client {
            tx,
            enabled: enabled.clone(),
        };
        c.record(Metric::FirstBoardShown);
        c.record(Metric::FirstBoardShown);
        drop(c);
        worker(path.clone(), url.clone(), enabled.clone(), rx, true);
        let json = server.join().map_err(|_| anyhow::anyhow!("server"))??;
        let value: serde_json::Value = serde_json::from_str(&json)?;
        assert_eq!(value.as_object().map(|m| m.len()), Some(10));
        assert_eq!(value["schema_version"], 2);
        assert_eq!(value["channel"], serde_json::to_value(guard::channel())?);
        assert_eq!(value["install_id"], id.to_string());
        assert_eq!(value["events"].as_array().map(Vec::len), Some(1));
        assert_eq!(value["events"][0]["kind"], "first_board_shown");
        assert_eq!(value["system_profile"]["os"], value["os"]);
        assert_eq!(value["system_profile"]["arch"], value["arch"]);
        let system: crate::telemetry::SystemProfile =
            serde_json::from_value(value["system_profile"].clone())?;
        assert!(
            system.os_major == "unknown"
                || (system.os_major.len() <= 4
                    && system.os_major.bytes().all(|c| c.is_ascii_digit()))
        );
        assert!(value["environment"].get("project_files_bucket").is_none());
        assert_eq!(value["environment"]["concurrent_agents_max"], "1");
        let _: crate::telemetry::EnvironmentProfile =
            serde_json::from_value(value["environment"].clone())?;
        assert_eq!(
            fs::read_to_string(dir.join("telemetry-last-sent.json"))?,
            json
        );
        let cache = storage::CACHE
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        assert!(cache.1.is_some());
        assert_eq!(cache.2, Some(json.clone()));
        assert!(storage::milestones(&path, id).contains(&Metric::FirstBoardShown));
        let listener = TcpListener::bind("127.0.0.1:0")?;
        let url = format!("http://{}/v1/events", listener.local_addr()?);
        let server = std::thread::spawn(move || receive(listener, "302 Found\r\nLocation: /other"));
        let (tx, rx) = mpsc::sync_channel(4);
        let c = Client {
            tx,
            enabled: enabled.clone(),
        };
        c.record(Metric::FirstBoardShown);
        c.record(Metric::TimeBoard);
        drop(c);
        worker(path.clone(), url.clone(), enabled, rx, true);
        let redirected = server.join().map_err(|_| anyhow::anyhow!("server"))??;
        assert!(!redirected.contains("first_board_shown"));
        assert_eq!(queue::load(&path, id, &url).len(), 1);
        assert_eq!(
            fs::read_to_string(dir.join("telemetry-last-sent.json"))?,
            json
        );
        assert!(storage::reset(&path, Uuid::new_v4()));
        assert!(!dir.join("telemetry-last-sent.json").exists());
        assert!(!dir.join("telemetry-milestones.json").exists());
        fs::remove_dir_all(dir)?;
        Ok(())
    }

    #[test]
    fn reenable_does_not_repeat_start() {
        let (tx, rx) = mpsc::sync_channel(10);
        let c = Client {
            tx,
            enabled: Arc::new(AtomicBool::new(true)),
        };
        let mut started = false;
        start_session(&mut started, |m| c.record(m));
        c.enabled.store(false, Ordering::Release);
        c.enabled.store(true, Ordering::Release);
        start_session(&mut started, |m| c.record(m));
        assert_eq!(rx.try_iter().count(), 2);
    }

    static WORKER_TEST: std::sync::Mutex<()> = std::sync::Mutex::new(());
    #[test]
    fn failed_delivery_leaves_milestone_pending() -> anyhow::Result<()> {
        let _lock = WORKER_TEST.lock().unwrap_or_else(|e| e.into_inner());
        let dir = std::env::temp_dir().join(Uuid::new_v4().to_string());
        let path = dir.join("usage-buffer.json");
        let listener = TcpListener::bind("127.0.0.1:0")?;
        let url = format!("http://{}/v1/events", listener.local_addr()?);
        let server = std::thread::spawn(move || receive(listener, "503 Unavailable"));
        let (tx, rx) = mpsc::sync_channel(4);
        let enabled = Arc::new(AtomicBool::new(true));
        let c = Client {
            tx,
            enabled: enabled.clone(),
        };
        c.record(Metric::FirstBoardShown);
        drop(c);
        worker(path.clone(), url.clone(), enabled, rx, true);
        server.join().map_err(|_| anyhow::anyhow!("server"))??;
        let id = storage::identity(&path).ok_or_else(|| anyhow::anyhow!("id"))?;
        assert_eq!(queue::load(&path, id, &url).len(), 1);
        let seen = storage::milestones(&path, id);
        fs::remove_dir_all(dir)?;
        assert!(seen.is_empty());
        Ok(())
    }

    fn record_and_quit(path: &std::path::Path, url: &str, kind: Metric) {
        let (tx, rx) = mpsc::sync_channel(4);
        let enabled = Arc::new(AtomicBool::new(true));
        let c = Client {
            tx,
            enabled: enabled.clone(),
        };
        c.record(kind);
        drop(c);
        worker(path.to_owned(), url.to_owned(), enabled, rx, true);
    }

    #[test]
    fn milestone_outlives_97_undelivered_batches() -> anyhow::Result<()> {
        let _lock = WORKER_TEST.lock().unwrap_or_else(|e| e.into_inner());
        let dir = std::env::temp_dir().join(Uuid::new_v4().to_string());
        let path = dir.join("usage-buffer.json");
        let listener = TcpListener::bind("127.0.0.1:0")?;
        let offline = format!("http://{}/v1/events", listener.local_addr()?);
        drop(listener);
        record_and_quit(&path, &offline, Metric::OnboardingCompleted);
        for _ in 0..96 {
            record_and_quit(&path, &offline, Metric::TimeChat);
        }
        let id = storage::identity(&path).ok_or_else(|| anyhow::anyhow!("id"))?;
        assert!(storage::milestones(&path, id).is_empty());
        let mut batches = queue::load(&path, id, &offline);
        assert_eq!(batches.len(), 96);

        let listener = TcpListener::bind("127.0.0.1:0")?;
        let url = format!("http://{}/v1/events", listener.local_addr()?);
        let server = std::thread::spawn(move || -> anyhow::Result<Vec<String>> {
            (0..97)
                .map(|_| receive(listener.try_clone()?, "204 No Content"))
                .collect()
        });
        let on = AtomicBool::new(true);
        for _ in 0..12 {
            queue::deliver(&path, id, &url, &mut batches, &on, 0, false);
        }
        assert!(batches.is_empty());
        assert!(storage::milestones(&path, id).contains(&Metric::OnboardingCompleted));
        // Reached once more after the delivery: it doesn't go again.
        let (tx, rx) = mpsc::sync_channel(4);
        let enabled = Arc::new(AtomicBool::new(true));
        let c = Client {
            tx,
            enabled: enabled.clone(),
        };
        c.record(Metric::OnboardingCompleted);
        c.record(Metric::TimeEditor);
        drop(c);
        worker(path.clone(), url, enabled, rx, true);
        let sent = server.join().map_err(|_| anyhow::anyhow!("server"))??;
        assert_eq!(sent.concat().matches("onboarding_completed").count(), 1);
        // The oldest counter made room for the milestone, which went before the others.
        assert_eq!(sent.concat().matches("time_chat").count(), 95);
        assert!(sent[0].contains("onboarding_completed"));
        fs::remove_dir_all(dir)?;
        Ok(())
    }

    #[test]
    fn milestone_outlives_a_week_offline() -> anyhow::Result<()> {
        let _lock = WORKER_TEST.lock().unwrap_or_else(|e| e.into_inner());
        let dir = std::env::temp_dir().join(Uuid::new_v4().to_string());
        let path = dir.join("usage-buffer.json");
        let id = storage::identity(&path).ok_or_else(|| anyhow::anyhow!("id"))?;
        let old = queue::now() - 8 * 86400;
        let batch = |kind: &str| {
            serde_json::json!({
                "batch_id":Uuid::new_v4(),"channel":"beta","local":true,
                "events":[{"kind":kind,"at":old}]
            })
        };
        let queued = [batch("onboarding_completed"), batch("time_chat")];
        fs::write(&path, serde_json::to_vec(&(id, queued))?)?;
        let listener = TcpListener::bind("127.0.0.1:0")?;
        let url = format!("http://{}/v1/events", listener.local_addr()?);
        let server = std::thread::spawn(move || receive(listener, "204 No Content"));
        record_and_quit(&path, &url, Metric::TimeEditor);
        let json = server.join().map_err(|_| anyhow::anyhow!("server"))??;
        let sent: serde_json::Value = serde_json::from_str(&json)?;
        let events: Vec<Event> = serde_json::from_value(sent["events"].clone())?;
        assert_eq!(
            events.iter().map(|e| e.kind).collect::<Vec<_>>(),
            [Metric::OnboardingCompleted]
        );
        assert!(events.iter().all(|e| queue::now() - e.at < 60));
        // Only one batch goes at quitting; today's counter waits for the next start.
        let left = queue::load(&path, id, &url);
        assert_eq!(left.len(), 1);
        assert_eq!(left[0].events[0].kind, Metric::TimeEditor);
        assert!(storage::milestones(&path, id).contains(&Metric::OnboardingCompleted));
        fs::remove_dir_all(dir)?;
        Ok(())
    }

    #[test]
    fn rejected_batches_do_not_block_following_events() -> anyhow::Result<()> {
        let dir = std::env::temp_dir().join(Uuid::new_v4().to_string());
        fs::create_dir(&dir)?;
        let path = dir.join("usage-buffer.json");
        let id = Uuid::new_v4();
        let event = Event {
            at: queue::now(),
            kind: Metric::TimeChat,
            value: None,
            reason: None,
            provider: None,
            adapter: None,
        };
        for status in [
            "408 Timeout",
            "429 Too Many Requests",
            "500 Error",
            "400 Bad Request",
            "422 Invalid",
        ] {
            let listener = TcpListener::bind("127.0.0.1:0")?;
            let url = format!("http://{}/v1/events", listener.local_addr()?);
            let retry =
                status.starts_with("408") || status.starts_with("429") || status.starts_with("500");
            let server = std::thread::spawn(move || -> anyhow::Result<()> {
                receive(listener.try_clone()?, status)?;
                if !retry {
                    // The same events without the environment, then the next batch.
                    receive(listener.try_clone()?, status)?;
                    receive(listener, "204 No Content")?;
                }
                Ok(())
            });
            let mut batches = vec![];
            let mut events = vec![event; 129];
            events[0].kind = Metric::FirstBoardShown;
            queue::store(&path, id, &url, &mut batches, &mut events);
            queue::deliver(
                &path,
                id,
                &url,
                &mut batches,
                &AtomicBool::new(true),
                0,
                false,
            );
            // The milestone of a rejected batch isn't sent again: it would be rejected forever.
            queue::store(&path, id, &url, &mut batches, &mut vec![]);
            assert_eq!(batches.len(), if retry { 2 } else { 0 }, "{status}");
            assert!(storage::milestones(&path, id).is_empty());
            server.join().map_err(|_| anyhow::anyhow!("server"))??;
        }
        fs::remove_dir_all(dir)?;
        Ok(())
    }

    #[test]
    fn rapid_opt_out_preserves_only_pending_milestones() -> anyhow::Result<()> {
        // Isolate the global generation from the other worker tests.
        if std::env::var_os("FLUX_TEST_TOGGLE_CHILD").is_none() {
            let child = std::process::Command::new(std::env::current_exe()?)
                .args([
                    "rapid_opt_out_preserves_only_pending_milestones",
                    "--nocapture",
                ])
                .env("FLUX_TEST_TOGGLE_CHILD", "1")
                .output()?;
            anyhow::ensure!(
                child.status.success(),
                "{}",
                String::from_utf8_lossy(&child.stderr)
            );
            return Ok(());
        }
        let dir = std::env::temp_dir().join(Uuid::new_v4().to_string());
        let path = dir.join("usage-buffer.json");
        let listener = TcpListener::bind("127.0.0.1:0")?;
        let url = format!("http://{}/v1/events", listener.local_addr()?);
        let server = std::thread::spawn(move || receive(listener, "204 No Content"));
        let (tx, rx) = mpsc::sync_channel(32);
        let enabled = Arc::new(AtomicBool::new(true));
        let c = Client {
            tx,
            enabled: enabled.clone(),
        };
        let mut started = false;
        start_session(&mut started, |m| c.record(m));
        c.record(Metric::TimeBoard);
        c.record(Metric::FirstProjectOpened);
        c.enabled.store(false, Ordering::Release);
        EPOCH.fetch_add(1, Ordering::AcqRel);
        c.record(Metric::FirstCommitMade);
        c.enabled.store(true, Ordering::Release);
        start_session(&mut started, |m| c.record(m));
        c.record(Metric::TimeEditor);
        drop(c);
        worker(path.clone(), url, enabled, rx, true);
        let json = server.join().map_err(|_| anyhow::anyhow!("server"))??;
        let batch: serde_json::Value = serde_json::from_str(&json)?;
        let events: Vec<Event> = serde_json::from_value(batch["events"].clone())?;
        let kinds: Vec<_> = events.into_iter().map(|e| e.kind).collect();
        fs::remove_dir_all(dir)?;
        assert_eq!(
            kinds,
            [
                Metric::AppFirstLaunch,
                Metric::FirstProjectOpened,
                Metric::TimeEditor
            ]
        );
        Ok(())
    }

    #[test]
    #[ignore = "requires a local telemetry receiver via FLUX_TELEMETRY_URL"]
    fn upgrade_loopback_receiver() -> anyhow::Result<()> {
        let dir = std::env::temp_dir().join(Uuid::new_v4().to_string());
        fs::create_dir(&dir)?;
        fs::write(dir.join("settings.json"), r#"{"share_usage":true}"#)?;
        let path = dir.join("usage-buffer.json");
        let url = guard::target(Some(&path)).map_err(|_| anyhow::anyhow!("missing receiver"))?;
        anyhow::ensure!(url.starts_with("http://127.0.0.1:"));
        let (tx, rx) = mpsc::sync_channel(10);
        let enabled = Arc::new(AtomicBool::new(true));
        let c = Client {
            tx,
            enabled: enabled.clone(),
        };
        let mut started = false;
        start_session(&mut started, |m| c.record(m));
        c.record(Metric::FirstProjectOpened);
        c.record(Metric::TimeEditor);
        drop(c);
        worker(path.clone(), url, enabled, rx, false);
        let batch: serde_json::Value =
            serde_json::from_slice(&fs::read(dir.join("telemetry-last-sent.json"))?)?;
        let events: Vec<Event> = serde_json::from_value(batch["events"].clone())?;
        assert_eq!(
            events.iter().map(|e| e.kind).collect::<Vec<_>>(),
            [Metric::SessionStart, Metric::TimeEditor]
        );
        fs::remove_dir_all(dir)?;
        Ok(())
    }

    #[test]
    fn new_install_sends_each_milestone_once() -> anyhow::Result<()> {
        let _lock = WORKER_TEST.lock().unwrap_or_else(|e| e.into_inner());
        let dir = std::env::temp_dir().join(Uuid::new_v4().to_string());
        let path = dir.join("usage-buffer.json");
        let listener = TcpListener::bind("127.0.0.1:0")?;
        let url = format!("http://{}/v1/events", listener.local_addr()?);
        let server = std::thread::spawn(move || receive(listener, "204 No Content"));
        let (tx, rx) = mpsc::sync_channel(32);
        let enabled = Arc::new(AtomicBool::new(true));
        let c = Client {
            tx,
            enabled: enabled.clone(),
        };
        for kind in storage::MILESTONES {
            c.record(kind);
            c.record(kind);
        }
        drop(c);
        worker(path.clone(), url, enabled, rx, true);
        let json = server.join().map_err(|_| anyhow::anyhow!("server"))??;
        let batch: serde_json::Value = serde_json::from_str(&json)?;
        let events: Vec<Event> = serde_json::from_value(batch["events"].clone())?;
        assert_eq!(
            events.iter().map(|e| e.kind).collect::<Vec<_>>(),
            storage::MILESTONES
        );
        let id = storage::startup_identity(&path, false).ok_or_else(|| anyhow::anyhow!("id"))?;
        assert_eq!(storage::milestones(&path, id).len(), 10);
        fs::remove_dir_all(dir)?;
        Ok(())
    }

    #[test]
    fn old_version_and_channel_reach_receiver() -> anyhow::Result<()> {
        let listener = TcpListener::bind("127.0.0.1:0")?;
        let url = format!("http://{}/v1/events", listener.local_addr()?);
        let server = std::thread::spawn(move || receive(listener, "204 No Content"));
        let batch: crate::services::telemetry::Batch = serde_json::from_value(serde_json::json!({
            "batch_id":Uuid::new_v4(),"channel":"beta","app_version":"0.11.0-beta.4","local":true,
            "events":[{"kind":"session_start","at":queue::now()}]
        }))?;
        assert!(super::super::delivery::send(&url, Uuid::new_v4(), &batch).is_ok());
        let json = server.join().map_err(|_| anyhow::anyhow!("server"))??;
        let sent: serde_json::Value = serde_json::from_str(&json)?;
        assert_eq!(sent["channel"], "beta");
        assert_eq!(sent["app_version"], "0.11.0-beta.4");
        Ok(())
    }
}
