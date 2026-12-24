//! Code completion without a window: the items of the servers' answers, the query that filters
//! and sorts them (fuzzy, by `filterText`, prefix matches first, the server's order among equally
//! good matches), the text a request was made for and the changes since, and accepting an item —
//! its edits at every cursor, snippets expanded, additional edits in the same step.

/// The enums, one per file.
mod enums {
    pub(super) mod mode;
}
/// The structs, one per file.
mod structs {
    pub(super) mod item;
    pub(super) mod item_edit;
    pub(super) mod item_list;
    pub(super) mod item_match;
    pub(super) mod origin;
    pub(super) mod snippet_session;
    pub(super) mod source;
    pub(super) mod target;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    pub(super) mod accepting;
    pub(super) mod documentation;
    pub(super) mod filtering;
    pub(super) mod item;
    pub(super) mod item_edit;
    pub(super) mod origin;
    pub(super) mod sessions;
    pub(super) mod snippet_session;
    pub(super) mod source;
    pub(super) mod words;
}

pub use enums::mode::Mode;
pub use implementations::accepting::{
    accept_with_session, additional_transaction, detect_indent_unit,
};
pub use implementations::documentation::{documentation_blocks, signature_of};
#[cfg(test)]
use implementations::filtering::starts_with_ignoring_case;
pub use implementations::filtering::{query_groups, rank};
pub use implementations::sessions::{
    at_cursors, invoked, is_trigger_character, request_context, source_matches,
};
use implementations::words::{MAX_QUERY_CHARS, word_end};
pub use implementations::words::{is_word_char, query_at, word_start};
pub use structs::item::Item;
pub use structs::item_edit::ItemEdit;
pub use structs::item_list::ItemList;
pub use structs::item_match::Match;
pub use structs::origin::Origin;
pub use structs::snippet_session::SnippetSession;
pub use structs::source::Source;
pub use structs::target::Target;
