use std::collections::HashMap;
use std::path::PathBuf;

use crate::diff::FileChangeEntry;

#[derive(Debug, Clone)]
pub(in crate::model::translate) struct TrackedFileChange {
    pub(in crate::model::translate) changes: Vec<FileChangeEntry>,
    pub(in crate::model::translate) pre_snapshots: HashMap<PathBuf, String>,
}
