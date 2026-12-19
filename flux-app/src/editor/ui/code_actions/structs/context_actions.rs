use std::time::Instant;

use gpui::{FocusHandle, SharedString, Task, WeakEntity};

use crate::editor::model::code_actions::Row;
use crate::workspace::Workspace;

// --- The popup ---

pub(crate) struct ContextActions {
    pub(in crate::editor::ui::code_actions) focus_handle: FocusHandle,
    /// The editor: the chosen action is applied with the keyboard back there.
    pub(in crate::editor::ui::code_actions) previous_focus: Option<FocusHandle>,
    pub(in crate::editor::ui::code_actions) workspace: WeakEntity<Workspace>,
    pub(in crate::editor::ui::code_actions) rows: Vec<Row>,
    /// Servers still answering.
    pub(in crate::editor::ui::code_actions) pending: usize,
    /// Why the document has no server to ask yet.
    pub(in crate::editor::ui::code_actions) waiting: Option<SharedString>,
    /// Speed search.
    pub(in crate::editor::ui::code_actions) query: String,
    /// Among the rows the query lets through.
    pub(in crate::editor::ui::code_actions) selected: usize,
    /// The user moved the highlight (↑↓): it stays on its action as answers come in. Until then
    /// it is on the first row — the best fix, once the servers have answered.
    pub(in crate::editor::ui::code_actions) moved: bool,
    /// The height of the status line and the rows before the last answer changed it, and when:
    /// the popup's height glides from there ([`motion::SMOOTH`]).
    ///
    /// [`motion::SMOOTH`]: crate::base::motion::SMOOTH
    pub(in crate::editor::ui::code_actions) grown: Option<(f32, Instant)>,
    pub(in crate::editor::ui::code_actions) _requests: Vec<Task<()>>,
}
