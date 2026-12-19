use std::sync::atomic::Ordering;

use crate::agents::model::composer::FileSearch;

impl Drop for FileSearch {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}
