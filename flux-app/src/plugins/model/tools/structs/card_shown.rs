use serde_json::Value;

/// What a card asks the session to show: a question under the call's request.
pub(crate) struct CardShown {
    pub request: String,
    /// Claude's name of the tool.
    pub tool_name: String,
    pub tool_use_id: String,
    pub input: Value,
    pub title: String,
    pub subtitle: Option<String>,
    pub replaced: bool,
}
