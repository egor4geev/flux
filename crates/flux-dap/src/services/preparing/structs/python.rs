use std::path::PathBuf;

use flux_lsp::install::PythonVersion;

/// The interpreter a program is debugged with.
pub(in crate::services::preparing) struct Python {
    pub(in crate::services::preparing) program: PathBuf,
    pub(in crate::services::preparing) version: PythonVersion,
    /// The folder it was started in: `uv run --directory app` goes to another one.
    pub(in crate::services::preparing) cwd: PathBuf,
    /// What `uv run` and the like add to its variables.
    pub(in crate::services::preparing) env: Vec<(String, String)>,
}
