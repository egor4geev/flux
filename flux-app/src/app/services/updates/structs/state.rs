use std::path::PathBuf;

/// What Flux remembers between launches about updates.
#[derive(Debug, Clone, Default, PartialEq)]
pub(in crate::app::services::updates) struct State {
    /// The version the user skipped ("0.2.0").
    pub(in crate::app::services::updates) skipped: Option<String>,
    /// When Flux last asked for a new version (Unix seconds).
    pub(in crate::app::services::updates) last_check: Option<u64>,
    pub(in crate::app::services::updates) path: Option<PathBuf>,
}
