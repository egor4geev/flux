use gpui::App;

use crate::welcome::ui::whats_new::{Choices, News, Notes};

impl News {
    /// The notes of this version; the choices are the settings'.
    pub fn load(cx: &App) -> Self {
        Self {
            notes: Notes::current(),
            choices: Choices::current(cx),
        }
    }
}
