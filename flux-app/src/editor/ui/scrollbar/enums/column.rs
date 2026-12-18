// --- Marks ---

/// A column of the lane.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(in crate::editor::ui::scrollbar) enum Column {
    Changes,
    Matches,
    Problems,
}
