//! Starting and finding other programs: git, language servers, the Claude CLI, the plugins'
//! programs, `!` commands.

/// Command extensions, program lookup and process operations.
mod implementations {
    mod command;
    pub(super) mod lifecycle;
    pub(super) mod process_tree;
    pub(super) mod program_lookup;
    pub(super) mod stderr;
    pub(super) mod test_timeouts;
}

pub use crate::api::{Background, ProcessEntry};
#[cfg(windows)]
pub use implementations::lifecycle::terminate_tree;
pub use implementations::lifecycle::{
    alive, interrupt_process_group, kill_group_of, kill_process_group, kill_tree, spawn_detached,
    spawn_process_group, terminate,
};
pub use implementations::process_tree::descendants;
#[cfg(any(windows, target_os = "macos", target_os = "linux"))]
pub use implementations::process_tree::executable;
#[cfg(any(windows, target_os = "macos"))]
pub use implementations::process_tree::{list, started};
pub use implementations::program_lookup::{
    developer_dir_exists, find_in_path, has_macos_developer_tools, is_dev_tool_stub_in,
    is_executable, is_macos_dev_tool_stub, program_dirs, program_files,
};
pub use implementations::stderr::{redirect_stderr, stderr_unread};
pub use implementations::test_timeouts::{TEST_WAIT_SCALE, test_wait};
