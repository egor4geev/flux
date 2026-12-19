use crate::agents::model::cards::Choice;

#[derive(Debug, Clone, PartialEq)]
pub(in crate::agents) struct Row {
    pub(in crate::agents) label: String,
    pub(in crate::agents) choice: Choice,
    /// The key that takes it besides its number: "↵", "Esc".
    pub(in crate::agents) hint: Option<&'static str>,
}
