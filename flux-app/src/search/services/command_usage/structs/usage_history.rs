use std::collections::HashMap;
use std::path::PathBuf;

use crate::search::services::command_usage::Usage;

/// The palette's memory, shared by every window.
#[derive(Debug, Default)]
pub struct CommandUsage {
    pub(in crate::search::services::command_usage) commands: HashMap<String, Usage>,
    /// Where the memory is saved; `None` — kept in memory only (a scenario).
    pub(in crate::search::services::command_usage) path: Option<PathBuf>,
}
