/// The field's formatting (API 0.5): the Markdown marks Telegram reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::plugins::ui::conversation::view) enum Mark {
    Bold,
    Italic,
    Strikethrough,
    Spoiler,
    Monospace,
}
