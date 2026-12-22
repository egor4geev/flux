use std::time::Instant;

use gpui::Entity;

use flux_base::input::TextInput;

#[derive(Default)]
pub(crate) struct CardState {
    pub(crate) highlighted: usize,
    /// The field for what Claude should do instead (deny, reject, keep planning).
    pub(crate) field: Option<Entity<TextInput>>,
    /// AskUserQuestion: the question on screen, the chosen options of each, their "Other" text.
    pub(crate) step: usize,
    pub(crate) chosen: Vec<Vec<usize>>,
    pub(crate) other: Vec<Option<Entity<TextInput>>>,
    /// When the card (its question on screen) came into view: picks wait [`SETTLE`](crate::model::cards::settled) after it.
    pub(crate) shown: Option<Instant>,
}
