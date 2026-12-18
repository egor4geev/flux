use flux_git::CommitDetails;

use crate::git::ui::commit::details::ChangedFile;

/// What was read for a selection.
#[derive(Debug, Clone)]
pub(in crate::git::ui::commit::details) enum Loaded {
    Reading,
    Failed(String),
    Ready {
        /// Newest first, as selected.
        commits: Vec<CommitDetails>,
        files: Vec<ChangedFile>,
    },
}
