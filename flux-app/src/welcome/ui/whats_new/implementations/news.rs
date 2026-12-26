use gpui::App;

use crate::welcome::ui::whats_new::{Choices, News, Notes};

impl News {
    /// The notes of this version; the choices are the settings'.
    pub fn load(cx: &App) -> Self {
        Self {
            notes: Notes::current(),
            show_opening: false,
            choices: Choices::current(cx),
        }
    }
}
