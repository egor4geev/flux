//! A search query: text and flags. The semantics are the same for in-document search and project
//! search: both build a `grep_regex` matcher from the same [`SearchQuery`].

/// The structs, one per file.
mod structs {
    pub(super) mod query_error;
    pub(super) mod search_query;
}
/// Methods and conversions by type.
mod implementations {
    mod query_error;
    mod search_query;
}

pub use structs::query_error::QueryError;
pub use structs::search_query::SearchQuery;
