//! Test helpers: real repositories in temporary directories — a working tree with an identity, a
//! bare remote, a teammate's clone that pushes to it. The user's global git config (rerere, signing,
//! `pull.rebase`) must not change what the tests see: the repositories turn those off locally.

/// The structs, one per file.
mod structs {
    pub(super) mod sandbox;
}
/// Methods by type and free functions by purpose.
mod implementations {
    pub(super) mod files;
    pub(super) mod repository_setup;
    pub(super) mod revisions;
    mod sandbox;
}

pub(crate) use implementations::files::read;
pub(crate) use implementations::files::write;
use implementations::repository_setup::configure;
pub(crate) use implementations::repository_setup::git;
use implementations::repository_setup::run;
pub(crate) use implementations::repository_setup::url;
pub(crate) use implementations::revisions::branch;
pub(crate) use implementations::revisions::commit_all;
pub(crate) use implementations::revisions::head;
pub(crate) use implementations::revisions::oid;
pub(crate) use structs::sandbox::Sandbox;
