//! Matches and summaries returned by searches and file walks.

/// The structs, one per file.
mod structs {
    pub(super) mod buffer_matches;
    pub(super) mod file_matches;
    pub(super) mod fuzzy_match;
    pub(super) mod grep_summary;
    pub(super) mod line_match;
    pub(super) mod path_match;
    pub(super) mod walk_summary;
}

pub use structs::buffer_matches::BufferMatches;
pub use structs::file_matches::FileMatches;
pub use structs::fuzzy_match::FuzzyMatch;
pub use structs::grep_summary::GrepSummary;
pub use structs::line_match::LineMatch;
pub use structs::path_match::PathMatch;
pub use structs::walk_summary::WalkSummary;
