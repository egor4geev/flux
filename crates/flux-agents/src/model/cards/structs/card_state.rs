use std::time::Instant;

#[derive(Default)]
pub(crate) struct CardState {
    pub(crate) highlighted: usize,
    /// "…" was pressed: the rare answers are in sight.
    pub(crate) more: bool,
    /// AskUserQuestion: the question on screen and the furthest one the user got to, the chosen
    /// options of each, the user's own words.
    pub(crate) step: usize,
    pub(crate) reached: usize,
    pub(crate) chosen: Vec<Vec<usize>>,
    pub(crate) other: Vec<String>,
    /// When the card (its question on screen) came into view: picks wait [`SETTLE`](crate::model::cards::settled) after it.
    pub(crate) shown: Option<Instant>,
}
