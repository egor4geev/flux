use std::fs;
use std::path::Path;

use crate::services::install::Staging;

impl Staging {
    pub(in crate::services::install) fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for Staging {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.path).ok();
    }
}
