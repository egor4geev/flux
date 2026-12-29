use super::super::{
    AgentProvider, BlockReason, Client, ErrorReason, Event, EventValue, Metric, TelemetryMode,
    TelemetrySink, TelemetryStatus,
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
use super::super::enums::command::Command;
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
        profile::UPDATED.store(true, Ordering::Relaxed);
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

pub fn init(cx: &mut App) {
    let Some(path) = settings::file_path(cx).map(|p| p.with_file_name("usage-buffer.json")) else {
        return;
    };
    let Ok(url) = guard::target(Some(&path)) else {
        let off = !settings::share_usage(cx);
        let file = path.clone();
        cx.background_executor()
            .spawn(async move {
                let _disk = storage::DISK.lock().unwrap_or_else(|e| e.into_inner());
                if let Some(id) = storage::identity(&file) {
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
            worker(path, url, enabled, rx);
            let _ = quit.send(());
        });
    record(Metric::AppFirstLaunch);
    record(Metric::SessionStart);
    cx.observe_global::<Settings>(|cx| {
        if let Some(client) = CLIENT.get() {
            let on = settings::share_usage(cx);
            if client.enabled.swap(on, Ordering::AcqRel) != on {
                if on {
                    record(Metric::AppFirstLaunch);
                    record(Metric::SessionStart);
                } else {
                    EPOCH.fetch_add(1, Ordering::AcqRel);
                    let _ = client.tx.try_send(Command::Wake);
                }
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
fn worker(path: PathBuf, url: String, enabled: Arc<AtomicBool>, rx: Receiver<Command>) {
    let Some(mut id) = storage::identity(&path) else {
        return;
    };
    storage::load_cache(&path, id);
    let mut epoch = 0;
    let mut events = Vec::new();
    let mut batches = queue::load(&path, id, &url);
    let mut seen = storage::milestones(&path, id);
    seen.extend(
        batches
            .iter()
            .flat_map(|b| &b.events)
            .map(|event| event.kind)
            .filter(|kind| storage::milestone(*kind)),
    );
    if !enabled.load(Ordering::Acquire) {
        batches.clear();
        let _ = std::fs::remove_file(&path);
    }
    let interval = Duration::from_secs(120);
    let mut next = Instant::now() + interval;
    loop {
        let msg = rx.recv_timeout(next.saturating_duration_since(Instant::now()));
        let closing = matches!(msg, Err(RecvTimeoutError::Disconnected) | Ok(Command::Quit));
        if !current(epoch) {
            epoch = EPOCH.load(Ordering::Acquire);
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
                seen.clear();
            }
        }
        if !enabled.load(Ordering::Acquire) {
            if closing {
                break;
            }
            next = Instant::now() + interval;
            continue;
        }
        if let Ok(Command::Event(generation, event)) = msg
            && generation == epoch
        {
            if !storage::milestone(event.kind) {
                events.push(event)
            } else if seen.insert(event.kind) {
                events.push(event);
                // Checkpoint pending events without splitting every milestone into a separate POST.
                queue::store(&path, id, &url, &mut batches.clone(), &mut events.clone());
                if let Ok(data) = serde_json::to_vec(&(id, &seen)) {
                    storage::write(&path.with_file_name("telemetry-milestones.json"), &data);
                }
            }
        }
        if !closing && Instant::now() < next && events.len() < 128 {
            continue;
        }
        queue::store(&path, id, &url, &mut batches, &mut events);
        queue::deliver(&path, id, &url, &mut batches, &enabled, epoch, closing);
        next = Instant::now() + interval;
        if closing {
            break;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        fs,
        io::{BufRead, BufReader, Read, Write},
        net::TcpListener,
    };
    use uuid::Uuid;
    fn receive(listener: TcpListener, redirect: bool) -> anyhow::Result<String> {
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
        let status = if redirect {
            "302 Found\r\nLocation: /other"
        } else {
            "204 No Content"
        };
        write!(
            socket,
            "HTTP/1.1 {status}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
        )?;
        Ok(json)
    }

    #[test]
    fn loopback_milestones_cache_and_redirects() -> anyhow::Result<()> {
        let dir = std::env::temp_dir().join(Uuid::new_v4().to_string());
        let path = dir.join("usage-buffer.json");
        let id = storage::identity(&path).ok_or_else(|| anyhow::anyhow!("id"))?;
        let listener = TcpListener::bind("127.0.0.1:0")?;
        let url = format!("http://{}/v1/events", listener.local_addr()?);
        let server = std::thread::spawn(move || receive(listener, false));
        let (tx, rx) = mpsc::sync_channel(4);
        let enabled = Arc::new(AtomicBool::new(true));
        let c = Client {
            tx,
            enabled: enabled.clone(),
        };
        c.record(Metric::FirstBoardShown);
        c.record(Metric::FirstBoardShown);
        drop(c);
        worker(path.clone(), url.clone(), enabled.clone(), rx);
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
        assert_eq!(value["environment"]["project_files_bucket"], "<100");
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
        let server = std::thread::spawn(move || receive(listener, true));
        let (tx, rx) = mpsc::sync_channel(4);
        let c = Client {
            tx,
            enabled: enabled.clone(),
        };
        c.record(Metric::FirstBoardShown);
        c.record(Metric::TimeBoard);
        drop(c);
        worker(path.clone(), url.clone(), enabled, rx);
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
}
