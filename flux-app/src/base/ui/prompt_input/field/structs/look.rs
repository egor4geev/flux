/// How a stretch of the field's text looks: the parent's styling of what is typed
/// ([`PromptInput::set_styling`](crate::base::ui::prompt_input::field::structs::prompt_input::PromptInput::set_styling)).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Look {
    pub bold: bool,
    pub italic: bool,
    pub strikethrough: bool,
    /// The code font, on a faint background.
    pub code: bool,
    /// A link's text: the accent, underlined.
    pub link: bool,
    /// On the spoiler's veil (lighter than the feed's: the text stays readable).
    pub spoiler: bool,
}
