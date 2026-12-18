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
//! [`crate::editor::lsp::MERGE_DEADLINE`] shows; a later answer joins the list when it comes. A trigger
//! character asks the servers that have it.
//!
//! Motion: the menu pops out of its word once a session (typing narrows it in place, on the side
//! it took when it appeared); a menu that closes without an accepted item fades out where it was,
//! taking no input. An accepted item's text takes the menu's place at once.

/// The enums, one per file.
mod enums {
    pub(super) mod mode;
}
/// The structs, one per file.
mod structs {
    pub(super) mod completion_menu;
    pub(super) mod ghost;
    pub(super) mod item;
    pub(super) mod item_edit;
    pub(super) mod item_list;
    pub(super) mod item_match;
    pub(super) mod origin;
    pub(super) mod pending_edits;
    pub(super) mod placement;
    pub(super) mod request;
    pub(super) mod session;
    pub(super) mod source;
    pub(super) mod target;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    pub(super) mod accepting;
    pub(super) mod completion_keys;
    pub(super) mod documentation;
    pub(super) mod drawing;
    pub(super) mod editor_hooks;
    pub(super) mod filtering;
    pub(super) mod item;
    pub(super) mod item_edit;
    pub(super) mod origin;
    pub(super) mod sessions;
    pub(super) mod source;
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

use enums::mode::Mode;
use implementations::accepting::{accept, additional_transaction};
use implementations::documentation::documentation_blocks;
use implementations::drawing::MAX_VISIBLE_ROWS;
#[cfg(test)]
use implementations::filtering::starts_with_ignoring_case;
use implementations::filtering::{query_groups, rank};
use implementations::sessions::{
    at_cursors, close, confirm, invoked, is_showing, move_selection, session, session_mut, sources,
    start,
};
use implementations::words::{
    MAX_QUERY_CHARS, in_comment_or_string, is_word_char, query_at, word_end, word_start,
};
use structs::ghost::Ghost;
use structs::item::Item;
use structs::item_edit::ItemEdit;
use structs::item_list::ItemList;
use structs::item_match::Match;
use structs::origin::Origin;
use structs::pending_edits::PendingEdits;
use structs::placement::Placement;
use structs::request::Request;
use structs::session::Session;
use structs::source::Source;
use structs::target::Target;
