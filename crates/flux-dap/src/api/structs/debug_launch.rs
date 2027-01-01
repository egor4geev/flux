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
    /// The project as the window knows it. An adapter knows files by their real paths: those under
    /// the real path of this folder come back under this one.
    pub root: PathBuf,
    /// The adapter's program with its arguments.
    pub program: PathBuf,
    pub args: Vec<String>,
    pub env: Vec<(String, String)>,
    pub cwd: PathBuf,
    pub transport: Transport,
    pub start: StartKind,
    /// The arguments of the `launch` or `attach` request.
    pub arguments: Value,
    /// The `launch` arguments of one more session with the same adapter, for the page the program
    /// serves: it starts once the program has printed a local address, `{url}` in them.
    pub page: Option<Value>,
    /// The program prints where the adapter does: what comes from the adapter's own output is the
    /// program's.
    pub shares_output: bool,
}
