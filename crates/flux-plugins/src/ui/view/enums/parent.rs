/// Where an element sits: it decides its insets and how it takes space.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::ui::view) enum Parent {
    Root,
    Column,
    Row,
    /// A strip across an island: a choice in it takes the strip's width.
    Strip,
    /// A column of a part with insets of its own (API 0.12): a page, a card, a group.
    Block,
    /// A row of such a part.
    Line,
    /// A strip at the bottom of the window: small muted texts.
    Foot,
    /// A column in the middle of its room: its texts are centered.
    Middle,
}
