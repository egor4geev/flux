use crate::welcome::ui::whats_new::{Notes, all_notes, latest_up_to, parse_version};

/// The running version, as Cargo knows it ("0.1.0").
pub(in crate::welcome::ui::whats_new) const RUNNING: &str = env!("CARGO_PKG_VERSION");

impl Notes {
    /// The notes Help → What's New shows: the running version's, else the latest version's before
    /// it that has notes.
    pub fn current() -> Option<Notes> {
        latest_up_to(&all_notes(), RUNNING)
    }

    /// "0.1" — the version as the title names it.
    pub fn short_version(&self) -> String {
        match parse_version(&self.version) {
            Some((major, minor, _)) => format!("{major}.{minor}"),
            None => self.version.clone(),
        }
    }
}
