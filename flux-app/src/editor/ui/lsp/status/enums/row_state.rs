use flux_lsp::ServerStatus;

/// What a server is doing.
pub(crate) enum RowState {
    Starting,
    Installing(Option<f32>),
    Running,
    Busy {
        title: Option<String>,
        message: Option<String>,
        percentage: Option<u32>,
    },
    /// A project it couldn't load.
    Problem(ServerStatus),
    Stopped,
    Failed(String),
    NotInstalled,
    CannotInstall(String),
    InstallFailed(String),
}
