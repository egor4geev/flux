//! History: the log of a repository with filters (the Git window), one commit in detail, the
//! branches that contain a commit, the history of a file and of a range of its lines.
//!
//! Commits come newest first in `--date-order` (a commit before its parents, as the graph needs),
//! page by page (`skip`, `limit`).

/// The structs, one per file.
mod structs {
    pub(super) mod log_commit;
}
/// Methods by type and free functions by purpose.
mod implementations {
    pub(super) mod details;
    pub(super) mod line_counts;
    mod log_commit;
    pub(super) mod path_history;
    pub(super) mod query;
    pub(super) mod record_parsing;
}

pub use crate::api::{CommitDetails, FileRevision, LogFilter};
pub use implementations::details::branches_containing;
pub use implementations::details::commit_details;
pub use implementations::details::is_pushed;
pub use implementations::line_counts::{LineCounts, commit_line_counts, line_counts};
pub use implementations::path_history::file_history;
pub use implementations::path_history::line_history;
use implementations::query::LOG_FORMAT;
pub use implementations::query::log;
use implementations::record_parsing::parse_commit;
use implementations::record_parsing::records;
pub use structs::log_commit::LogCommit;
