//! Keeping up with the remotes, as JetBrains IDEs do: Fetch (every remote, stale remote branches
//! pruned), Pull (a remote branch into the current one: merge, rebase or fast-forward only), Update
//! Project (the current branch from its upstream, merge or rebase, local changes stashed around it)
//! and Update of a branch that isn't checked out (fast-forward only).
//!
//! Progress comes from git's stderr as for push ([`PushProgress`](crate::PushProgress)).

/// The structs, one per file.
mod structs {
    pub(super) mod fetch_result;
    pub(super) mod upstream;
}
/// Methods by type and free functions by purpose.
mod implementations {
    mod fetch_result;
    pub(super) mod fetching;
    pub(super) mod updates;
}

pub use crate::api::{PullMode, UpdateMethod, UpdateResult};
use implementations::fetching::count_commits;
pub use implementations::fetching::fetch;
pub use implementations::updates::fast_forward;
pub use implementations::updates::pull;
#[cfg(test)]
use implementations::updates::tests::quiet;
pub use implementations::updates::update;
pub use structs::fetch_result::FetchResult;
use structs::upstream::Upstream;
