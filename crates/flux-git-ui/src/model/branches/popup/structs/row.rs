use crate::model::branches::popup::RowKind;

/// A visible row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Row {
    pub kind: RowKind,
    pub depth: usize,
    /// What the row shows: a branch's last part inside a folder, its full name otherwise.
    pub label: String,
    /// Matched characters of the label.
    pub positions: Vec<usize>,
    /// How well a branch matches the query (higher is better).
    pub score: u32,
    pub expanded: bool,
    /// A line above it parts it from the group before.
    pub rule: bool,
}
