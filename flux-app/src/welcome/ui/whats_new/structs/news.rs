use crate::welcome::ui::whats_new::{Choices, Notes};

/// What's New as it is open: the notes and the choices made in it but not saved yet.
pub struct News {
    pub(in crate::welcome::ui::whats_new) notes: Option<Notes>,
    pub(in crate::welcome::ui::whats_new) show_opening: bool,
    pub(in crate::welcome::ui::whats_new) choices: Choices,
}
