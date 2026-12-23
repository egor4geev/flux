//! Repositories of a project. A project root may be inside a repository (`flux ~/dev/x/crates`), be
//! one, or contain several (a folder with independent repositories, submodules): like JetBrains
//! IDEs, Flux works with all of them — a file belongs to the innermost repository containing it.

/// The structs, one per file.
mod structs {
    pub(super) mod repository;
}
/// Methods by type and free functions by purpose.
mod implementations {
    pub(super) mod discovery;
    mod repository;
}

pub use implementations::discovery::create_repo;
pub use implementations::discovery::find_repos;
pub use implementations::discovery::repo_for;
#[cfg(test)]
pub(crate) use implementations::discovery::tests;
pub use structs::repository::Repo;
