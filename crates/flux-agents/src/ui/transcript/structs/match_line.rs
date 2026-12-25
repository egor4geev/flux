use flux_agent::EntryId;

/// Where a match of the search was drawn: its entry, its number among the entry's matches, the top
/// of its line in the window and the line's height.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(in crate::ui::transcript) struct MatchLine {
    pub(in crate::ui::transcript) of: (EntryId, usize),
    pub(in crate::ui::transcript) top: f32,
    pub(in crate::ui::transcript) height: f32,
}
