use std::path::PathBuf;

/// An update unpacked and checked, waiting for Flux to quit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Prepared {
    /// The new `Flux.app`, unpacked into the cache (Windows: the folder of the new files).
    pub app: PathBuf,
    /// The running `Flux.app` it replaces (Windows: the running Flux's folder).
    pub target: PathBuf,
    pub version: crate::Version,
}
