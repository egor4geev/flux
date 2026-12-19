use std::path::PathBuf;

/// One git command: `git -C <dir> <global options> <args>`.
pub struct GitCommand {
    pub(in crate::services::cli) dir: PathBuf,
    pub(in crate::services::cli) globals: Vec<String>,
    pub(in crate::services::cli) args: Vec<String>,
    pub(in crate::services::cli) envs: Vec<(String, String)>,
    pub(in crate::services::cli) stdin: Option<Vec<u8>>,
    /// A long-lived process the caller talks to: stdin stays open, stderr is dropped.
    pub(in crate::services::cli) interactive: bool,
}
