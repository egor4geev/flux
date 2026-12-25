/// Where the page's own part stands in a section.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::ui::params) enum Slot {
    /// At the right end of the heading.
    Side,
    /// Between the heading and the cards.
    Over,
    /// Under the cards.
    Under,
}
