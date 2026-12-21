use std::path::PathBuf;

/// Where a server's command comes from.
#[derive(Debug, Clone, PartialEq)]
pub enum Source {
    /// Installed on the machine (PATH, Homebrew, rustup…): Flux uses it and leaves it alone.
    System(PathBuf),
    /// Installed by Flux; the version from its `install.json`, if known.
    Flux {
        version: Option<String>,
    },
    Missing,
}
