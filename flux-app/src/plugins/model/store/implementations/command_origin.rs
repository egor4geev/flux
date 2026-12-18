use std::path::PathBuf;

use flux_plugin::api::types::CommandSource;

use crate::plugins::model::store::CommandOrigin;

impl CommandOrigin {
    pub fn new(source: CommandSource) -> Self {
        Self {
            source,
            paths: Vec::new(),
            argument: None,
        }
    }

    pub fn with_paths(source: CommandSource, paths: Vec<PathBuf>) -> Self {
        Self {
            source,
            paths,
            argument: None,
        }
    }

    /// From a notification's action or a settings button, with what it carries.
    pub fn with_argument(source: CommandSource, argument: Option<String>) -> Self {
        Self {
            source,
            paths: Vec::new(),
            argument,
        }
    }
}
