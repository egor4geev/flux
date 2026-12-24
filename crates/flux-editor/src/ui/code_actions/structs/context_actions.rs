use std::rc::Rc;
use std::time::Instant;

use flux_lsp::LanguageServer;
use flux_lsp::lsp_types::CodeActionOrCommand;
use gpui::{App, FocusHandle, SharedString, Task};

use crate::diagnostics::Severity;
use crate::model::code_actions::Row;

/// Runs a selected LSP code action or command in the active window.
pub type RunCodeActionFn = Rc<dyn Fn(LanguageServer, CodeActionOrCommand, &mut App)>;

/// Displays a transient status message when a disabled code action row is selected.
pub type CodeActionMessageFn = Rc<dyn Fn(SharedString, &mut App)>;

// --- The popup ---

pub struct ContextActions {
    pub(in crate::ui::code_actions) focus_handle: FocusHandle,
    /// The editor: the chosen action is applied with the keyboard back there.
    pub(in crate::ui::code_actions) previous_focus: Option<FocusHandle>,
    pub(in crate::ui::code_actions) on_run: RunCodeActionFn,
    pub(in crate::ui::code_actions) on_message: CodeActionMessageFn,
    pub(in crate::ui::code_actions) rows: Vec<Row>,
    /// Of the worst problem there: the color of its fixes' bulbs.
    pub(in crate::ui::code_actions) severity: Option<Severity>,
    /// Servers still answering.
    pub(in crate::ui::code_actions) pending: usize,
    /// Why the document has no server to ask yet.
    pub(in crate::ui::code_actions) waiting: Option<SharedString>,
    /// Speed search.
    pub(in crate::ui::code_actions) query: String,
    /// Among the rows the query lets through.
    pub(in crate::ui::code_actions) selected: usize,
    /// The user moved the highlight (↑↓): it stays on its action as answers come in. Until then
    /// it is on the first row — the best fix, once the servers have answered.
    pub(in crate::ui::code_actions) moved: bool,
    /// The height of the status line and the rows before the last answer changed it, and when:
    /// the popup's height glides from there ([`motion::SMOOTH`]).
    ///
    /// [`motion::SMOOTH`]: flux_base::motion::SMOOTH
    pub(in crate::ui::code_actions) grown: Option<(f32, Instant)>,
    pub(in crate::ui::code_actions) _requests: Vec<Task<()>>,
}
