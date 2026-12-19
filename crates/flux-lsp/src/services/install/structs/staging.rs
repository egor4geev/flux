use std::path::PathBuf;

/// A directory of an install in progress; removed when dropped (after a commit it is gone already).
pub(in crate::services::install) struct Staging {
    pub(in crate::services::install) path: PathBuf,
}
