//! Fuzzy search through nucleo:
//! - small lists (the command palette: hundreds of rows) are matched synchronously, with
//!   [`match_list`];
//! - large lists of paths (file search: tens of thousands) use [`PathMatcher`]: nucleo matches on
//!   its own threads, and the list is filled right during the walk.
//!
//! - file names in Find in Files (part 10.4): [`match_file_names`] — only close matches of a query
//!   that can be a name, so a name typed among text queries gives its file.
//!
//! The query syntax is like fzf's: words separated by spaces are matched independently, `'word` is
//! an exact match, `^start`, `end$`, `!exclude`. Case is "smart": an uppercase letter in a word
//! makes that word case-sensitive.

/// The enums, one per file.
mod enums {
    pub(super) mod haystack;
}
/// The structs, one per file.
mod structs {
    pub(super) mod name_match;
    pub(super) mod path_injector;
    pub(super) mod path_matcher;
}
/// Methods by type and free functions by purpose.
mod implementations {
    pub(super) mod character_positions;
    pub(super) mod file_names;
    pub(super) mod list_matching;
    mod path_injector;
    mod path_matcher;
    pub(super) mod path_text;
}

pub use crate::api::{FuzzyMatch, PathMatch};
use enums::haystack::Haystack;
use implementations::character_positions::char_positions;
pub use implementations::file_names::{
    MIN_NAME_QUERY, is_name_query, match_file_names, min_name_score,
};
pub use implementations::list_matching::match_list;
use implementations::path_text::path_string;
pub use structs::name_match::NameMatch;
pub use structs::path_injector::PathInjector;
pub use structs::path_matcher::PathMatcher;
