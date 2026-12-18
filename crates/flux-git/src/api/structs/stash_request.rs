/// What to stash.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StashRequest {
    /// Empty — git's message ("WIP on main: …").
    pub message: String,
    pub include_untracked: bool,
    /// Staged changes stay staged in the working tree too (`--keep-index`).
    pub keep_index: bool,
    /// Only these paths (relative, `/`); empty — all changes.
    pub paths: Vec<String>,
}
