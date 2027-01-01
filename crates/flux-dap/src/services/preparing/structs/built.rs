use std::path::PathBuf;

/// A program of cargo's, ready to start.
pub(in crate::services::preparing) struct Built {
    pub(in crate::services::preparing) program: PathBuf,
    pub(in crate::services::preparing) args: Vec<String>,
    pub(in crate::services::preparing) cwd: PathBuf,
    /// What cargo adds to the variables of what it starts.
    pub(in crate::services::preparing) env: Vec<(String, String)>,
    /// It knows its lines and variables.
    pub(in crate::services::preparing) lines: bool,
}
