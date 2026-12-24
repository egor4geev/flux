use crate::model::cards::Choice;

/// A button of a permission, an edit or a plan.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Row {
    pub(crate) label: String,
    pub(crate) choice: Choice,
    /// Seldom needed: behind "…" until it is pressed.
    pub(crate) rare: bool,
}
