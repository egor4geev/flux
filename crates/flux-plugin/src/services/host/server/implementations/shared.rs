use std::net::Shutdown;
use std::sync::atomic::Ordering;

use crate::log::Level;
use crate::services::host::server::Shared;

impl Shared {
    pub(in crate::services::host::server) fn next_id(&self) -> u64 {
        self.next_id.fetch_add(1, Ordering::Relaxed)
    }

    pub(in crate::services::host::server) fn log(&self, level: Level, text: &str) {
        self.log.write(level, text);
        self.signal.logged();
    }

    /// Stops accepting, closes every connection; the plugin's answers in flight go nowhere.
    pub(in crate::services::host::server) fn shut_down(&self) {
        self.stop.store(true, Ordering::Relaxed);
        self.listener.lock().unwrap().take();
        for stream in self.connections.lock().unwrap().values() {
            let _ = stream.shutdown(Shutdown::Both);
        }
        self.pending.lock().unwrap().clear();
        self.streams.lock().unwrap().clear();
        self.sockets.lock().unwrap().clear();
        self.log(
            Level::Info,
            &format!("Server on 127.0.0.1:{} stopped", self.port),
        );
    }

    pub(in crate::services::host::server) fn stopped(&self) -> bool {
        self.stop.load(Ordering::Relaxed)
    }
}
