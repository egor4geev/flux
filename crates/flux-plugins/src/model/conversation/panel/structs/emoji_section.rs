use crate::emoji::Emoji;

/// A section of the emoji tab: the recent ones, a category, what the search found.
pub(crate) struct EmojiSection {
    /// In English, for `tr`; empty — no heading (the search's).
    pub(crate) title: &'static str,
    /// Its glyph in the strip; none — the recent ones' clock.
    pub(crate) icon: Option<&'static str>,
    pub(crate) items: Vec<&'static Emoji>,
}
