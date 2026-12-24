//! Code completion: the menu at the cursor with the language server's suggestions.
//!
//! A session starts when a word begins (its first character is typed), on a trigger character of
//! the server (`.`, `:`), or on ctrl-space: a `textDocument/completion` request goes out, and the
//! menu shows when the answer has matches. While it is open, the word from the session's start to
//! the cursor (the query) filters and sorts the items on our side: fuzzy, by `filterText`, prefix
//! matches first, the server's order (`sortText`) among equally good matches. An incomplete list
//! (`isIncomplete`) is requested again whenever the query changes. The items' edits refer to the
//! text at the request: the session keeps the changes made since and maps positions through them.
//!
//! The session ends on Esc, when the query stops being a word (a space, `(`), when the cursor
//! moves without an edit (arrows, a click), when the editor loses focus, and when an item is
//! accepted: Enter inserts (replaces the word up to the cursor), Tab replaces the whole word. The
//! item's additional edits (imports) go into the same undo step; if the item still has to be
//! resolved for them (`completionItem/resolve`), they follow as soon as it is.
//!
//! A document with helper servers (plugin API 0.4 `secondary`: Tailwind's classes, a linter) asks
//! them too: their items join the main server's (after them among equally good matches, without
//! the duplicates), each resolved and applied by its own server. What has come within
//! [`crate::lsp::MERGE_DEADLINE`] shows; a later answer joins the list when it comes. A trigger
//! character asks the servers that have it.
//!
//! The menu is one card: the items, and under a line the selected one's signature and
//! documentation, which come later without moving the rows (above the word they are over them).
//!
//! Motion: the menu pops out of its word once a session (typing narrows it in place, on the side
//! it took when it appeared); a menu that closes without an accepted item fades out where it was,
//! taking no input. An accepted item's text takes the menu's place at once.

/// The structs, one per file.
mod structs {
    pub(super) mod completion_menu;
    pub(super) mod ghost;
    pub(super) mod pending_edits;
    pub(super) mod placement;
    pub(super) mod request;
    pub(super) mod session;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    pub(super) mod completion_keys;
    pub(super) mod drawing;
    pub(super) mod editor_hooks;
    pub(super) mod rows;
    pub(super) mod sessions;
    pub(super) mod words;
}

pub use implementations::completion_keys::ConfirmInsert;
pub use implementations::completion_keys::ConfirmReplace;
pub use implementations::completion_keys::Dismiss;
pub use implementations::completion_keys::SelectNext;
pub use implementations::completion_keys::SelectNextPage;
pub use implementations::completion_keys::SelectPrevious;
pub use implementations::completion_keys::SelectPreviousPage;
pub use implementations::completion_keys::ShowCompletions;
pub use implementations::completion_keys::init;
pub use implementations::drawing::render;
pub use implementations::editor_hooks::actions;
pub use implementations::editor_hooks::extend_key_context;
pub use implementations::editor_hooks::text_changed;
pub use implementations::editor_hooks::typed;
pub use structs::completion_menu::CompletionMenu;

use implementations::drawing::MAX_VISIBLE_ROWS;
use implementations::rows::{KIND_GAP, KIND_SIZE, row};
use implementations::sessions::{
    close, confirm, is_showing, move_selection, session, session_mut, sources, start,
};
use implementations::words::in_comment_or_string;
use structs::ghost::Ghost;
use structs::pending_edits::PendingEdits;
use structs::placement::Placement;
use structs::request::Request;
use structs::session::Session;
