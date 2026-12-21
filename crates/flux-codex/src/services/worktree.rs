//! What a command run outside the sandbox changed in the project.
//!
//! In «Ask» (`read-only`) mode ChatGPT may write a file with a shell command (`printf … >> file`)
//! instead of `apply_patch`; once the user approves it, the command runs unsandboxed and Codex
//! reports no file change for it. Before such a command runs, [`Snapshot::take`] records the
//! project's files (tracked and untracked, not ignored) as a git tree; afterwards
//! [`Snapshot::changes`] compares the files with it, so the turn's «Done» card and its rollback
//! know them.
//!
//! The snapshot never touches the project's repository: git writes into a scratch index and a
//! scratch object folder that borrows the repository's objects (`GIT_ALTERNATE_OBJECT_DIRECTORIES`)
//! and is deleted with the snapshot. Projects outside git aren't tracked.

/// The structs, one per file.
mod structs {
    pub(super) mod snapshot;
}
/// The code: the methods of the snapshot (named as its file) and the git commands it runs.
mod implementations {
    pub(super) mod git_commands;
    mod snapshot;
}

use implementations::git_commands::{git_output, parse_name_status, text};
pub use structs::snapshot::Snapshot;
