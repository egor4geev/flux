use std::path::PathBuf;

/// A repository: its working tree and git directories, as canonical paths.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Repo {
    /// The top of the working tree.
    pub work_dir: PathBuf,
    /// This working tree's git directory: `.git`, or `.git/worktrees/<name>` of a linked worktree,
    /// or `.git/modules/<name>` of a submodule. HEAD and the index live here.
    pub git_dir: PathBuf,
    /// The shared git directory: refs, objects, config (the same as `git_dir` for a plain
    /// repository).
    pub common_dir: PathBuf,
}
