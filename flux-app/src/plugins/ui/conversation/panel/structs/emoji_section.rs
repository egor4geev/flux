use crate::plugins::emoji::Emoji;

/// A section of the emoji tab: the recent ones, a category, what the search found.
pub(in crate::plugins::ui::conversation::panel) struct EmojiSection {
    /// In English, for `tr`; empty — no heading (the search's).
    pub(in crate::plugins::ui::conversation::panel) title: &'static str,
    /// Its glyph in the strip; none — the recent ones' clock.
    pub(in crate::plugins::ui::conversation::panel) icon: Option<&'static str>,
    pub(in crate::plugins::ui::conversation::panel) items: Vec<&'static Emoji>,
}
