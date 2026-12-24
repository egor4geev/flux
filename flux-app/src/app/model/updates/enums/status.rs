use flux_update::Version;

/// Where Flux is with its updates, as Settings → Updates shows it: one line, one thing to do.
#[derive(Debug, Clone, PartialEq)]
pub enum Status {
    /// Not asked in this run.
    Waiting,
    Checking,
    Latest,
    /// The check failed: why.
    Failed(String),
    Found {
        version: Version,
        /// The user skipped it: no card, no mark in the sidebar.
        skipped: bool,
    },
    Downloading {
        version: Version,
        percent: u64,
    },
    /// The download is being unpacked and its signature checked.
    Preparing(Version),
    /// It installs when Flux restarts.
    Ready(Version),
}
