use crate::model::progress::StepState;

/// One step tracked in the progress strip (from agent tasks or an explicit progress update).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProgressStep {
    pub name: String,
    pub state: StepState,
    pub note: Option<String>,
    /// Optional agent identifier (`"claude"`, `"gemini"`, `"chatgpt"`) for multi-agent work.
    pub agent: Option<String>,
    /// Optional board anchor (`"page#part"`) navigated to when the step row is clicked.
    pub target: Option<String>,
}
