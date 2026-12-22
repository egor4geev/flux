/// How a group's notifications are shown (as in JetBrains: Balloon / Sticky balloon / No popup).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Display {
    /// A card that goes away by itself (errors stay).
    #[default]
    Balloon,
    /// A card that stays until closed.
    StickyBalloon,
    /// Only the journal.
    LogOnly,
    /// Nowhere: not even the journal.
    Hidden,
}
