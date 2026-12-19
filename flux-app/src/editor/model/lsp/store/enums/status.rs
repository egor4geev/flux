use flux_lsp::install;

#[derive(Debug, Clone, PartialEq)]
pub(in crate::editor::model::lsp::store) enum Status {
    /// Spawning, or `initialize` in flight.
    Starting,
    /// Not on the machine: Flux is installing it; the latest progress.
    Installing(Option<install::Progress>),
    Running,
    /// Not installed, and Flux has no way to install it: nothing to show.
    Unavailable,
    /// Not installed, and Flux can't install it here (gopls without Go): a quiet reason.
    CannotInstall(String),
    /// Not installed, and automatic installation is off (Settings): a quiet hint; a click opens
    /// Settings.
    NotInstalled,
    /// Installing failed (no network): an error; tried again like a stopped server.
    InstallFailed(String),
    /// Could not start, or exited; the reason is for the status bar.
    Failed(String),
    /// Stopped in the servers' popup (part 10.5): it stays so until started there; documents
    /// opened meanwhile wait for it.
    Stopped,
}
