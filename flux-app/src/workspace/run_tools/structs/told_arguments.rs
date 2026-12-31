use serde_json::Value;

/// What the project or a plugin has the debugger told besides what Flux tells it: it has the last
/// word, so it can be another program than the command names.
#[derive(Clone, Debug, PartialEq)]
pub(in crate::workspace::run_tools) struct ToldArguments {
    /// As they go, with the names of variables in place of the variables.
    pub(in crate::workspace::run_tools) value: Value,
    /// The fields the configuration itself has: the first on the card.
    pub(in crate::workspace::run_tools) own: Vec<String>,
    /// The variables that were in them, at any depth.
    pub(in crate::workspace::run_tools) variables: Vec<(String, String)>,
}
