use crate::model::progress::ProgressActionKind;

/// An action button rendered on the right side of the progress strip.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProgressAction {
    pub label: String,
    pub primary: bool,
    pub kind: ProgressActionKind,
    /// Hidden in narrow layouts when a question collapses into a single "Reply" button.
    pub wide_only: bool,
    /// Highlighted as a "Show on board" accent-outlined button.
    pub board_look: bool,
}
