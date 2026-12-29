use crate::ui::panel::CloseConfirmReason;

/// Pending inline confirmation before closing a board tab with active state.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CloseConfirm {
    pub board_id: String,
    pub title: String,
    pub reason: CloseConfirmReason,
}
