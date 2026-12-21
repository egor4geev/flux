use crate::model::automation::{Watch, watchers};

impl Drop for Watch {
    fn drop(&mut self) {
        watchers()
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .retain(|w| w.id != self.id);
    }
}
