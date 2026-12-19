use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use futures::channel::mpsc::UnboundedSender;

use crate::runtime::{MessageKind, PluginMessage};
use crate::services::host::plugin_output::LogSignal;

/// The window hears about new log lines at most this often; the rest at the end of the call.
const LOGGED_EVERY: Duration = Duration::from_millis(100);

impl LogSignal {
    pub fn new(plugin: Arc<str>, messages: UnboundedSender<PluginMessage>) -> Self {
        LogSignal {
            plugin,
            messages,
            last: Mutex::new(None),
            pending: AtomicBool::new(false),
        }
    }

    pub fn logged(&self) {
        let mut last = self.last.lock().unwrap();
        let now = Instant::now();
        if last.is_none_or(|last| now.duration_since(last) >= LOGGED_EVERY) {
            *last = Some(now);
            self.pending.store(false, Ordering::Relaxed);
            self.send();
        } else {
            self.pending.store(true, Ordering::Relaxed);
        }
    }

    /// Tells about the lines held back, if any.
    pub fn flush(&self) {
        if self.pending.swap(false, Ordering::Relaxed) {
            *self.last.lock().unwrap() = Some(Instant::now());
            self.send();
        }
    }

    fn send(&self) {
        let _ = self.messages.unbounded_send(PluginMessage {
            plugin: self.plugin.clone(),
            kind: MessageKind::Logged,
        });
    }
}
