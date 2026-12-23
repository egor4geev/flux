//! Project search: a parallel walk ([`crate::files`]) and line-by-line searching with
//! `grep-searcher` in each file. Results are streamed out, one file at a time.

/// The structs, one per file.
mod structs {
    pub(super) mod collector;
    pub(super) mod counters;
    pub(super) mod file_mask;
    pub(super) mod found_line;
    pub(super) mod grep_options;
}
/// Methods by type and free functions by purpose.
mod implementations {
    mod collector;
    mod counters;
    mod file_mask;
    mod grep_options;
    pub(super) mod line_matching;
    pub(super) mod project_search;
}

pub use crate::api::{FileMatches, GrepSummary, LineMatch};
use implementations::line_matching::{line_match, trim_line_terminator};
pub use implementations::project_search::search_project;
use structs::collector::Collector;
use structs::counters::Counters;
pub use structs::file_mask::FileMask;
use structs::found_line::FoundLine;
pub use structs::grep_options::GrepOptions;
