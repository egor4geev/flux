#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuestionOption {
    /// Option value sent back to the agent (e.g. `"1"` for ACP `oneOf`/`anyOf`, or equal to
    /// `label` for Claude).
    pub value: String,
    pub label: String,
    pub description: String,
    pub preview: Option<String>,
}
