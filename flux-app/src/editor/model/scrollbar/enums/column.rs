// --- Marks ---

/// A column of the lane.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(in crate::editor) enum Column {
    Changes,
    Matches,
    Problems,
}
