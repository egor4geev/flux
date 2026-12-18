use std::time::Instant;

use gpui::Entity;

use crate::base::input::TextInput;

#[derive(Default)]
pub(in crate::agents::ui::cards) struct CardState {
    pub(in crate::agents::ui::cards) highlighted: usize,
    /// The field for what Claude should do instead (deny, reject, keep planning).
    pub(in crate::agents::ui::cards) field: Option<Entity<TextInput>>,
    /// AskUserQuestion: the question on screen, the chosen options of each, their "Other" text.
    pub(in crate::agents::ui::cards) step: usize,
    pub(in crate::agents::ui::cards) chosen: Vec<Vec<usize>>,
    pub(in crate::agents::ui::cards) other: Vec<Option<Entity<TextInput>>>,
    /// When the card (its question on screen) came into view: picks wait [`SETTLE`](crate::agents::ui::cards::implementations::interaction::SETTLE) after it.
    pub(in crate::agents::ui::cards) shown: Option<Instant>,
}
