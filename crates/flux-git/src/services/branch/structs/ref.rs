use crate::services::branch::RefKind;

/// A branch or a tag.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ref {
    pub kind: RefKind,
    /// The short name: "main", "feature/x"; a remote branch with its remote: "origin/feature/x";
    /// a tag: "v1.0".
    pub name: String,
    /// The remote of a remote branch ("origin").
    pub remote: Option<String>,
    /// The commit (of a tag: the commit it points to).
    pub oid: String,
    /// A local branch's upstream ("origin/main") and how many commits it is ahead of it (outgoing)
    /// and behind it (incoming, as of the last fetch).
    pub upstream: Option<String>,
    pub ahead: u32,
    pub behind: u32,
    /// The upstream is configured but gone (deleted on the remote and pruned).
    pub upstream_gone: bool,
    /// HEAD is this branch.
    pub current: bool,
    /// The tip commit: its committer date (seconds since the epoch) and subject.
    pub time: i64,
    pub subject: String,
}
