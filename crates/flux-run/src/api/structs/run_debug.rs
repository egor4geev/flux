use serde::{Deserialize, Serialize};

/// How a configuration is debugged when that isn't what Flux does by itself: its `debug` table.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct RunDebug {
    /// The debug adapter, by its id, in place of the one Flux takes by the command.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub adapter: Option<String>,
    /// The adapter joins a program that runs already; the command isn't started.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub attach: bool,
    /// Whether the page the program serves is opened under the debugger too; none — as Flux finds
    /// right for the command.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub browser: Option<bool>,
    /// More for the adapter's `launch` or `attach` request, over what Flux says there.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub arguments: Option<serde_json::Value>,
}
