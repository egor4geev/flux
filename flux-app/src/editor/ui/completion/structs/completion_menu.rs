use crate::base::motion::Leaving;
use crate::editor::ui::completion::{Ghost, PendingEdits, Session};

/// Completion state of an editor (`Editor::completion`): the open session, and accepted items
/// whose additional edits are still being resolved. `None` in the editor when there is neither.
pub struct CompletionMenu {
    pub(in crate::editor::ui::completion) session: Option<Session>,
    /// The menu of a session that ended without an accepted item, fading out where it was.
    pub(in crate::editor::ui::completion) leaving: Option<Leaving<Ghost>>,
    pub(in crate::editor::ui::completion) pending: Vec<PendingEdits>,
    pub(in crate::editor::ui::completion) next_pending: u64,
}
