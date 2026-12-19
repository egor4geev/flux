//! Search in the terminal's scrollback and screen.
//!
//! alacritty's regex search runs a lazy DFA over the cells: a match never crosses a hard line break
//! but may continue through a line the terminal wrapped, and wide characters are covered whole.
//! The query semantics follow the file search (flux-search): literal unless `regex`, case ignored
//! unless `case_sensitive` (alacritty's own smart case is overridden either way), and a whole word
//! must not continue a word on either side (as with `rg -w`).

/// The enums, one per file.
mod enums {
    pub(super) mod search_error;
}
/// The structs, one per file.
mod structs {
    pub(super) mod search_match;
    pub(super) mod search_options;
    pub(super) mod search_results;
}
/// The code: the trait impls of the error (named as its file) and the search itself.
mod implementations {
    pub(super) mod scrollback_search;
    mod search_error;
}

pub use enums::search_error::SearchError;
pub(crate) use implementations::scrollback_search::search;
pub use structs::search_match::SearchMatch;
pub use structs::search_options::SearchOptions;
pub use structs::search_results::SearchResults;
