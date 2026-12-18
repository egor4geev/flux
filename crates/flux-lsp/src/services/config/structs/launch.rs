#[cfg(doc)]
use crate::services::config::SERVER_DIR;

use std::ffi::OsString;

use serde_json::Value;

/// What a server gets at start beyond its config: its `PATH`, and settings and options that depend
/// on the project and on what Flux installed.
pub(crate) struct Launch {
    pub path: OsString,
    /// The config's arguments, [`SERVER_DIR`] filled in.
    pub args: Vec<String>,
    /// Answers to `workspace/configuration` (an object; sections are looked up in it).
    pub settings: Value,
    pub initialization_options: Option<Value>,
}
