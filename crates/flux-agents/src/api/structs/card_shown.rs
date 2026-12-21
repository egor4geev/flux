use serde_json::Value;

/// What a plugin's confirmation card asks the session to show: a question under the call's
/// request.
pub struct CardShown {
    pub request: String,
    /// Claude's name of the tool.
    pub tool_name: String,
    pub tool_use_id: String,
    pub input: Value,
    pub title: String,
    pub subtitle: Option<String>,
    pub replaced: bool,
}
