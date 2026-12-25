use std::collections::HashMap;
use std::path::PathBuf;

/// The last files of each project (paths inside it), the latest first.
#[derive(Debug, Default)]
pub(in crate::search::services::recent_files) struct RecentFiles {
    pub(in crate::search::services::recent_files) projects: HashMap<PathBuf, Vec<PathBuf>>,
}
