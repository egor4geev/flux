use gpui::{App, SharedString};

use crate::i18n::tr;
use crate::plugins::ui::settings::Secret;

impl Secret {
    /// A value is saved or not: an empty field shows dots for a saved one.
    pub(in crate::plugins::ui::settings) fn mark_saved(&mut self, saved: bool, cx: &mut App) {
        self.saved = Some(saved);
        let placeholder = if saved {
            SharedString::from("••••••••")
        } else {
            tr("Not set").into()
        };
        self.row
            .input
            .update(cx, |input, cx| input.set_placeholder(placeholder, cx));
    }
}
