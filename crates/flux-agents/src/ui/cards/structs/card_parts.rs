/// What an approval's card has to show, for [`CardFit`](crate::ui::cards::CardFit).
#[derive(Clone, Debug, Default)]
pub(in crate::ui::cards) struct CardParts {
    /// The lines of what will run, wrapped as its box wraps them.
    pub(in crate::ui::cards) code: usize,
    /// The length of every fact's value.
    pub(in crate::ui::cards) facts: Vec<usize>,
    /// The length of the words about what has to stop.
    pub(in crate::ui::cards) stops: Option<usize>,
    /// An answer can hold for the session, and the card says for what.
    pub(in crate::ui::cards) keeps: bool,
    /// The place of the other questions, each folded into a line.
    pub(in crate::ui::cards) folded: f32,
}
