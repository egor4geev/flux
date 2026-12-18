use std::sync::atomic::Ordering;

use crate::agents::ui::composer::FileSearch;

impl Drop for FileSearch {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}
