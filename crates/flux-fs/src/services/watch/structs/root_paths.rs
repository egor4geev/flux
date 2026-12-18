use std::path::PathBuf;

/// Maps event paths back to the root as it was given: FSEvents reports real paths
/// (`/private/tmp/x/a.rs` for the root `/tmp/x`).
pub(in crate::services::watch) struct RootPaths {
    pub(in crate::services::watch) root: PathBuf,
    pub(in crate::services::watch) canonical: Option<PathBuf>,
}
