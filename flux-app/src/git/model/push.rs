//! The push dialog's logic without a window: what it reads about a repository, an upstream split
//! by the remotes that exist, a rejected push told from other failures, a commit's age.

/// The structs, one per file.
mod structs {
    pub(super) mod loaded;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    pub(super) mod ages;
    pub(super) mod rejection;
    pub(super) mod upstream;
}

pub(crate) use implementations::ages::age;
pub(crate) use implementations::ages::now_seconds;
pub(in crate::git) use implementations::rejection::is_rejected;
pub(in crate::git) use implementations::upstream::split_upstream;
pub(in crate::git) use structs::loaded::Loaded;
