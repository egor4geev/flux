use flux_git::CommitDetails;

/// What was read for a selection.
#[derive(Debug, Clone)]
pub(crate) enum Loaded {
    Reading,
    Failed(String),
    Ready {
        /// Newest first, as selected.
        commits: Vec<CommitDetails>,
    },
}
