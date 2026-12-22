//! The `claude` executable: where it is, its version, whether the user is signed in, and the
//! arguments of a session.

/// The structs, one per file.
mod structs {
    pub(super) mod auth_status;
    pub(super) mod claude_executable;
    pub(super) mod launch_options;
}
/// The code: the methods of the types above (named as their files) and the free functions by purpose.
mod implementations {
    pub(super) mod ask_print_mode;
    pub(super) mod claude_executable;
    pub(super) mod executable_search;
    pub(super) mod git_bash;
    mod launch_options;
    pub(super) mod version_check;
}

use implementations::ask_print_mode::{ask_answer, ask_args};
pub use implementations::claude_executable::ASK_STOPPED;
pub use implementations::executable_search::windows_install_paths;
use implementations::executable_search::{search_path, search_path_env};
pub use implementations::git_bash::{GIT_BASH_VARIABLE, git_bash, git_bash_in, terminal_env};
pub use implementations::version_check::{TESTED_VERSION, version_at_least};
pub use structs::auth_status::AuthStatus;
pub use structs::claude_executable::Cli;
pub use structs::launch_options::LaunchOptions;
