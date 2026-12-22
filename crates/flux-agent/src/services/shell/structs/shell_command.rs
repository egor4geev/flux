use std::sync::Arc;
use std::sync::atomic::AtomicBool;

/// Handle to a running `!` command.
#[derive(Debug, Clone)]
pub struct ShellCommand {
    pub(in crate::services::shell) group: i32,
    pub(in crate::services::shell) ended: Arc<AtomicBool>,
}
