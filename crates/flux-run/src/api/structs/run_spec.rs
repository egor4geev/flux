use std::path::PathBuf;

/// Fully resolved launch specification ready for a terminal or process runner.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RunSpec {
    pub program: String,
    pub args: Vec<String>,
    pub cwd: PathBuf,
    pub env: Vec<(String, String)>,
    pub pre_launch: Option<(String, Vec<String>)>,
}
