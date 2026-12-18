use std::path::PathBuf;

/// A temporary directory with canonical paths (`/private/var/…` on macOS).
pub(crate) struct Sandbox {
    pub(in crate::services::testing) _dir: tempfile::TempDir,
    pub root: PathBuf,
}
