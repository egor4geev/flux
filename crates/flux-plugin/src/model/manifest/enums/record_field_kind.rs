use crate::api::ChoiceOption;

/// What a field of a record holds.
#[derive(Debug, Clone, PartialEq)]
pub enum RecordFieldKind {
    /// A line of text.
    String,
    /// Several lines.
    Text,
    /// A switch.
    Bool,
    /// One of the options.
    Choice(Vec<ChoiceOption>),
    /// A coding agent id (`""` = default agent, or `"claude"`, `"gemini"`, …; API 0.7).
    Agent,
}
