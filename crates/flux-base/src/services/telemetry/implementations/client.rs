use super::super::{Client, Event, Metric, TelemetrySink};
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
        if self.enabled.load(Ordering::Acquire) {
            let _ = self.tx.try_send(Some(Event {
                kind,
                at: queue::now(),
            }));
        }
    }
}
pub fn record(kind: Metric) {
    if let Some(c) = CLIENT.get() {
        c.record(kind)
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
