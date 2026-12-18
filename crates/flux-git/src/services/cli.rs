//! Running git: which binary, with what environment, how errors and cancellation look.
//!
//! Every command runs in the repository's working tree (`git -C <dir>`) with:
//! - `core.quotepath=false` and no colors: paths and output come as they are;
//! - `GIT_TERMINAL_PROMPT=0` and a new session (`setsid`): git, ssh and credential helpers can't
//!   ask for a password on the terminal Flux was started from — the command fails instead of
//!   hanging;
//! - `LANGUAGE=en`: git's messages are English whatever the user's locale — the few errors Flux
//!   reads (local changes in the way, a branch that isn't merged) are recognized by their words;
//! - stdin closed unless the command gets input ([`GitCommand::stdin`]).
//!
//! Read-only commands ([`GitCommand::read_only`]) don't take optional locks
//! (`--no-optional-locks`): `git status` then doesn't rewrite the index, which would wake the
//! watcher and start another refresh.

/// The structs, one per file.
mod structs {
    pub(super) mod cancel;
    pub(super) mod git_command;
    pub(super) mod output;
}
/// Methods by type and free functions by purpose.
mod implementations {
    pub(super) mod binary_location;
    mod cancel;
    mod git_command;
    pub(super) mod process_control;
}

pub use crate::api::GitError;
pub use implementations::binary_location::git_binary;
use implementations::process_control::collect;
use implementations::process_control::new_session;
pub use structs::cancel::Cancel;
pub use structs::git_command::GitCommand;
pub use structs::output::Output;
