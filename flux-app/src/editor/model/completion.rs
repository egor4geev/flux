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
    pub(super) mod source;
    pub(super) mod words;
}

pub(in crate::editor) use enums::mode::Mode;
pub(in crate::editor) use implementations::accepting::{accept, additional_transaction};
pub(in crate::editor) use implementations::documentation::documentation_blocks;
#[cfg(test)]
use implementations::filtering::starts_with_ignoring_case;
pub(in crate::editor) use implementations::filtering::{query_groups, rank};
pub(in crate::editor) use implementations::sessions::{at_cursors, invoked};
use implementations::words::{MAX_QUERY_CHARS, word_end};
pub(in crate::editor) use implementations::words::{is_word_char, query_at, word_start};
pub(in crate::editor) use structs::item::Item;
pub(in crate::editor) use structs::item_edit::ItemEdit;
pub(in crate::editor) use structs::item_list::ItemList;
pub(in crate::editor) use structs::item_match::Match;
pub(in crate::editor) use structs::origin::Origin;
pub(in crate::editor) use structs::source::Source;
pub(in crate::editor) use structs::target::Target;
