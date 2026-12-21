use std::path::{Path, PathBuf};

use flux_agent::mcp_bridge::McpServerEntry;

/// Configuration knobs serialized into `thread/start` and `thread/resume`.
#[derive(Debug, Clone)]
pub struct ThreadConfigParams<'a> {
    pub cwd: &'a Path,
    pub ephemeral: bool,
    pub model: Option<&'a str>,
    pub sandbox: &'a str,
    pub approval_policy: &'a str,
    pub developer_instructions: Option<&'a str>,
    pub mcp_server: Option<&'a McpServerEntry>,
    pub additional_dirs: &'a [PathBuf],
    pub image_generation: bool,
}
