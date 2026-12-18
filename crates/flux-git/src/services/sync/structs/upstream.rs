/// A branch's upstream: the remote it comes from ("origin", or "." for a local branch), the branch
/// there (`refs/heads/main`), and the ref that follows it here, full and short
/// (`refs/remotes/origin/main`, "origin/main").
pub(in crate::services::sync) struct Upstream {
    pub(in crate::services::sync) remote: String,
    pub(in crate::services::sync) merge: String,
    pub(in crate::services::sync) full: String,
    pub(in crate::services::sync) short: String,
}
