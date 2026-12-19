use std::path::PathBuf;

#[derive(Debug, Default)]
pub(in crate::services::private) struct Known {
    pub(in crate::services::private) codex_home: Option<PathBuf>,
    pub(in crate::services::private) thread_id: Option<String>,
    pub(in crate::services::private) removed: bool,
}
