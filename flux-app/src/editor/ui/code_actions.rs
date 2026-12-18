//! ⌥↵ — Show Context Actions (part 9.2), as in JetBrains IDEs: a popup at the caret with what the
//! language servers offer there (`textDocument/codeAction`: quick fixes of the problems first,
//! then refactorings and source actions) and, at the bottom, Claude (Fix / Explain with Claude,
//! [`crate::agents::actions`]). A chosen action applies its edit to the open documents and the files
//! on disk (one undo step per document) or runs its command on the server.
//!
//! - Every server of the document is asked (Python: pyright and ruff), with the problems under
//!   the caret or the selection as the context — as the server published them, `data` included
//!   (ruff carries its fixes there).
//! - The popup is a window popup at the caret (`Workspace::toggle_modal` + `anchor_modal`): ↑↓,
//!   ↵, Esc, the mouse; typing filters the list (speed search, as in JetBrains); actions a server
//!   offers but can't apply here are dimmed with its reason.
//! - Applying: `codeAction/resolve` when the edit is left out and the server resolves; then the
//!   workspace edit ([`apply_edit`]: open documents through their editors, other files on disk,
//!   files created, renamed and deleted in order); then the command (`workspace/executeCommand`) —
//!   during which the server may send its own edits (`workspace/applyEdit`, [`apply_server_edit`]).
//! - Motion: Claude's rows are there at once, the servers' come later — they fade in where they
//!   go, the popup's height glides to them, and an action the user has moved to stays highlighted
//!   as rows come in above it.
//!
//! [`apply_edit`]: crate::editor::ui::code_actions::implementations::applying::apply_edit

/// The enums, one per file.
mod enums {
    pub(super) mod group;
    pub(super) mod row_action;
}
/// The structs, one per file.
mod structs {
    pub(super) mod context_actions;
    pub(super) mod row;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    pub(super) mod applying;
    pub(super) mod code_action_keys;
    pub(super) mod context_actions;
    pub(super) mod group;
    pub(super) mod rows;
    pub(super) mod server_questions;
}

pub(crate) use enums::group::Group;
pub(crate) use implementations::applying::apply_server_edit;
pub use implementations::code_action_keys::Confirm;
pub use implementations::code_action_keys::Dismiss;
pub use implementations::code_action_keys::SelectNext;
pub use implementations::code_action_keys::SelectPrevious;
pub use implementations::code_action_keys::ShowContextActions;
pub use implementations::code_action_keys::actions;
pub use implementations::code_action_keys::init;
pub use implementations::code_action_keys::render;
pub use implementations::code_action_keys::workspace_actions;
pub(crate) use implementations::rows::matches;
pub(crate) use structs::context_actions::ContextActions;

use enums::row_action::RowAction;
use implementations::applying::run_action;
use implementations::rows::{is_divided, rows_of, sort_rows};
use implementations::server_questions::{resolves_code_actions, show};
use structs::row::Row;
