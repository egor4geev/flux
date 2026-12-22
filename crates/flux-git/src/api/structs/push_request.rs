#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PushRequest {
    pub remote: String,
    /// The local branch to push (`main`).
    pub local_branch: String,
    /// The branch on the remote (`main`, `feature/x`).
    pub remote_branch: String,
    /// Make the remote branch the upstream of the local one (`-u`): a new branch.
    pub set_upstream: bool,
    /// `--force-with-lease`: overwrite the remote branch, unless someone pushed to it since the last
    /// fetch.
    pub force_with_lease: bool,
    /// Push tags too (`--follow-tags`: annotated tags of the pushed commits).
    pub tags: bool,
}
