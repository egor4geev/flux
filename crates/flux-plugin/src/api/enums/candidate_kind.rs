//! What a picked plugin is on disk: a folder or an archive.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CandidateKind {
    /// A folder with `flux-plugin.toml`: linked as a plugin under development (built with cargo
    /// when it has `Cargo.toml`).
    Folder,
    /// An archive (`.zip`, `.tar.gz`) with the plugin's folder: unpacked into the plugins folder.
    Archive,
}
