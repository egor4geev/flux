use std::fs;

use crate::services::install::Lock;

impl Drop for Lock {
    fn drop(&mut self) {
        fs::remove_file(&self.path).ok();
    }
}
