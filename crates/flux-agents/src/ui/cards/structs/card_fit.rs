/// How an approval's card takes its place in the chat ([`CardFit::of`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::ui::cards) struct CardFit {
    /// The card is no higher than this.
    pub(in crate::ui::cards) most: f32,
    /// The box with what will run is no higher than this, and scrolls.
    pub(in crate::ui::cards) code: f32,
    /// The box shows the beginning only: the card says how much there is.
    pub(in crate::ui::cards) cut: bool,
    /// The strip over the message field, which says the same as the card's head.
    pub(in crate::ui::cards) strip: bool,
    /// The words about what an answer for the session holds for; without them the button's tooltip
    /// says it.
    pub(in crate::ui::cards) keeps: bool,
    /// Not everything fits even so: what runs and the facts scroll as one. What has to stop is by
    /// the answers and never scrolls.
    pub(in crate::ui::cards) scrolls: bool,
    /// Hardly anything would be left to scroll: the head scrolls too, the warning loses its box,
    /// the answers their long words, and the gaps shrink.
    pub(in crate::ui::cards) tight: bool,
}
