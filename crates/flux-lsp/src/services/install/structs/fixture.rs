/// A fake GitHub and nodejs.org on disk: `file://` URLs, which curl serves like any other.
pub(in crate::services::install) struct Fixture {
    pub(in crate::services::install) root: tempfile::TempDir,
}
