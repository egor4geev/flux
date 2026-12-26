use crate::model::progress::{ProgressAction, ProgressQuestion, ProgressStep, StripKind};

/// Pure view-model computed for one frame of the progress strip.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ProgressSnapshot {
    pub visible: bool,
    pub kind: StripKind,
    pub title: Option<String>,
    pub text: String,
    pub side: Option<String>,
    pub steps: Vec<ProgressStep>,
    pub question: Option<ProgressQuestion>,
    pub actions: Vec<ProgressAction>,
    pub can_expand: bool,
    pub can_dismiss: bool,
    pub loud_primary: bool,
    pub full_board: bool,
    pub show_board_button: bool,
    /// When a simple single-select `PendingKind::Questions` is rendered directly in the strip, its
    /// pending id is reported here so the chat does not draw a duplicate card above the strip.
    pub strip_owns_pending_id: Option<String>,
}
