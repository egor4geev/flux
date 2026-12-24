/// Which corners of a card a row's background must follow: rounding doesn't clip in gpui.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Corners {
    /// The first row of the card.
    pub(in crate::ui::params) top: bool,
    /// The last one.
    pub(in crate::ui::params) bottom: bool,
}
