use crate::services::branch::Ref;

/// The branches and tags of a repository.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Refs {
    /// Sorted by name; a remote's `HEAD` symref is left out.
    pub local: Vec<Ref>,
    pub remote: Vec<Ref>,
    pub tags: Vec<Ref>,
    /// Local branches checked out recently, newest first, without the current one (from the HEAD
    /// reflog; at most [`RECENT_LIMIT`](crate::branch::RECENT_LIMIT)).
    pub recent: Vec<String>,
    /// The remotes, in config order.
    pub remotes: Vec<String>,
}
