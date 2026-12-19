use std::time::Instant;

use gpui::Entity;

use crate::base::input::TextInput;

#[derive(Default)]
pub(in crate::agents) struct CardState {
    pub(in crate::agents) highlighted: usize,
    /// The field for what Claude should do instead (deny, reject, keep planning).
    pub(in crate::agents) field: Option<Entity<TextInput>>,
    /// AskUserQuestion: the question on screen, the chosen options of each, their "Other" text.
    pub(in crate::agents) step: usize,
    pub(in crate::agents) chosen: Vec<Vec<usize>>,
    pub(in crate::agents) other: Vec<Option<Entity<TextInput>>>,
    /// When the card (its question on screen) came into view: picks wait [`SETTLE`](crate::agents::model::cards::settled) after it.
    pub(in crate::agents) shown: Option<Instant>,
}
