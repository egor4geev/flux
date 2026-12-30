use std::path::PathBuf;

use serde_json::Value;

use super::super::enums::start_kind::StartKind;
use super::super::enums::transport::Transport;

/// Everything to start a session with: the adapter's process and what it is asked. The program is
/// built, the adapter is installed.
#[derive(Clone, Debug, PartialEq)]
pub struct DebugLaunch {
    /// The [`DebugAdapter`](super::debug_adapter::DebugAdapter) by its id.
    pub adapter: String,
    /// The adapter's program with its arguments.
    pub program: PathBuf,
    pub args: Vec<String>,
    pub env: Vec<(String, String)>,
    pub cwd: PathBuf,
    pub transport: Transport,
    pub start: StartKind,
    /// The arguments of the `launch` or `attach` request.
    pub arguments: Value,
}
