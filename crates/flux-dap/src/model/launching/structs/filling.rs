use std::path::PathBuf;

/// What the placeholders of an adapter stand for
/// ([`DebugAdapter::arguments`](crate::DebugAdapter::arguments)).
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Filling {
    pub(crate) root: PathBuf,
    pub(crate) cwd: PathBuf,
    /// The command as it is written.
    pub(crate) command: String,
    pub(crate) command_args: Vec<String>,
    /// The file to debug and the arguments after it.
    pub(crate) program: String,
    pub(crate) args: Vec<String>,
    pub(crate) env: Vec<(String, String)>,
    /// Where Flux installed the adapter.
    pub(crate) adapter_dir: Option<PathBuf>,
    pub(crate) port: Option<u16>,
}
