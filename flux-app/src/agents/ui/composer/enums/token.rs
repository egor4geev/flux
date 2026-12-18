/// What the text at the caret asks for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::agents::ui::composer) enum Token {
    /// `@query`: a project file.
    Mention {
        range: std::ops::Range<usize>,
        query: String,
    },
    /// `/query` at the start of the message: a slash command.
    Command {
        range: std::ops::Range<usize>,
        query: String,
    },
}
