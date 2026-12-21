use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Outcome of calling a plugin tool.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum PluginToolOutcome {
    Completed {
        output: Value,
        summary: Option<String>,
        /// True when the returned data contains text authored by another person (taints the run).
        #[serde(default)]
        contains_foreign_text: bool,
    },
    Error(String),
}
