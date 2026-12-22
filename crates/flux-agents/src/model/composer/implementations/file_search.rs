use std::sync::atomic::Ordering;

use crate::model::composer::FileSearch;

impl Drop for FileSearch {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}
