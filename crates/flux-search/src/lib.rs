//! Search without a UI:
//! - [`fuzzy`] — fuzzy search: synchronous over small lists ([`match_list`], the command palette)
//!   and on nucleo threads over the project paths ([`PathMatcher`], file search); files by name in
//!   Find in Files ([`match_file_names`]);
//! - [`files`] — the project root ([`find_vcs_root`]) and a file walk that respects `.gitignore`
//!   ([`walk_files`]);
//! - [`buffer`] — search and replace in a document ([`find_all`], [`replace_all`]);
//! - [`grep`] — project search ([`search_project`]), results streamed file by file.
//!
//! The query ([`SearchQuery`]) is the same for document search and project search: literal or
//! regular expression, case-sensitive or not, whole word.
//!
//! Positions in a document are characters (as throughout flux); columns in project search results
//! are also characters within a line. Anything that can take more than a millisecond is designed
//! for a background thread and accepts a cancellation flag.

/// Matches and summaries returned to callers.
mod api;
/// Queries, document search and fuzzy matching.
mod model {
    pub mod buffer;
    pub mod fuzzy;
    pub(crate) mod query;
}
/// Walking the project and searching files on disk.
mod services {
    pub mod files;
    pub mod grep;
}

pub use api::{
    BufferMatches, FileMatches, FuzzyMatch, GrepSummary, LineMatch, PathMatch, WalkSummary,
};
pub use model::buffer::{MAX_BUFFER_MATCHES, find_all, replace_all, replacement_for};
pub use model::fuzzy::{
    MIN_NAME_QUERY, NameMatch, PathInjector, PathMatcher, is_name_query, match_file_names,
    match_list,
};
pub use model::query::{QueryError, SearchQuery};
pub use model::{buffer, fuzzy};
pub use services::files::{MAX_FILES, find_vcs_root, walk_files};
pub use services::grep::{FileMask, GrepOptions, search_project};
pub use services::{files, grep};
