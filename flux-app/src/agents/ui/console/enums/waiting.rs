use crate::agents::model::console::QuickQuestion;
use crate::agents::ui::console::QuickPermission;

/// What a live session's row shows open under it while the session waits.
#[derive(Clone)]
pub(in crate::agents::ui::console) enum Waiting {
    /// A question card, as last drawn (its step, its picks).
    Question(QuickQuestion),
    /// An inline permission request (command or edit).
    Permission(QuickPermission),
    /// A plan's approval.
    Plan,
}
