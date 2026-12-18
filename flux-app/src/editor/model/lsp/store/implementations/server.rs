use std::sync::atomic::Ordering;

use crate::editor::model::lsp::store::Server;

impl Drop for Server {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}
