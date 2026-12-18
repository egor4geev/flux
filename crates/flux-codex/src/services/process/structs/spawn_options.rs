use std::path::PathBuf;

use flux_agent::ProxyConfig;

/// Launch parameters for a `codex app-server --stdio` subprocess.
#[derive(Debug, Clone)]
pub struct SpawnOptions {
    pub program: PathBuf,
    pub args: Vec<String>,
    pub cwd: PathBuf,
    pub proxy: ProxyConfig,
    pub extra_env: Vec<(String, String)>,
}
