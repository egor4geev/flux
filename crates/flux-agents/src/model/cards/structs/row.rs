use crate::model::cards::Choice;

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Row {
    pub(crate) label: String,
    pub(crate) choice: Choice,
    /// The key that takes it besides its number: "↵", "Esc".
    pub(crate) hint: Option<&'static str>,
}
