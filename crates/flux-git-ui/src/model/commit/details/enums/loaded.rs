use flux_git::CommitDetails;

use crate::model::commit::details::ChangedFile;

/// What was read for a selection.
#[derive(Debug, Clone)]
pub(crate) enum Loaded {
    Reading,
    Failed(String),
    Ready {
        /// Newest first, as selected.
        commits: Vec<CommitDetails>,
        files: Vec<ChangedFile>,
    },
}
