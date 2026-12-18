use crate::agents::ui::cards::Choice;

#[derive(Debug, Clone, PartialEq)]
pub(in crate::agents::ui::cards) struct Row {
    pub(in crate::agents::ui::cards) label: String,
    pub(in crate::agents::ui::cards) choice: Choice,
    /// The key that takes it besides its number: "↵", "Esc".
    pub(in crate::agents::ui::cards) hint: Option<&'static str>,
}
