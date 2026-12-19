use std::time::Instant;

/// Rows kept on screen while a reading that is to replace them runs.
#[derive(Clone, Copy)]
pub(in crate::git::ui::log::view) struct Stale {
    /// Since when (a reading that took over from another keeps its time).
    pub(in crate::git::ui::log::view) since: Instant,
    /// How many rows the reading reads from the start.
    pub(in crate::git::ui::log::view) limit: usize,
    /// Another filter: the new rows are shown from the top.
    pub(in crate::git::ui::log::view) top: bool,
}
