use std::path::PathBuf;

use serde_json::Value;

use crate::model::launching::Filling;

/// What a command has come to: the adapter's process and what it is asked.
pub(in crate::services::preparing) struct Told {
    pub(in crate::services::preparing) program: String,
    /// The adapter listens on the port of `filling`; without one it talks through its stdin and
    /// stdout.
    pub(in crate::services::preparing) args: Vec<String>,
    /// Where the adapter works.
    pub(in crate::services::preparing) cwd: PathBuf,
    /// Over what the adapter is always told.
    pub(in crate::services::preparing) arguments: Value,
    pub(in crate::services::preparing) page: Option<Value>,
    pub(in crate::services::preparing) shares_output: bool,
    pub(in crate::services::preparing) filling: Filling,
}
