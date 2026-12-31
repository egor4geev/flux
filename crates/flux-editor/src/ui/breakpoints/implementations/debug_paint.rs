use gpui::{App, Entity, Window};

use crate::Editor;
use crate::ui::breakpoints::DebugPaint;
use crate::ui::breakpoints::implementations::mouse::listen;

impl DebugPaint {
    /// Under everything: the line where the program stands.
    pub(in crate::ui) fn paint_line(&mut self, window: &mut Window) {
        if let Some(line) = self.line.take() {
            window.paint_quad(line);
        }
    }

    /// In the gutter, over Git's stripe.
    pub(in crate::ui) fn paint_gutter(
        &mut self,
        editor: &Entity<Editor>,
        window: &mut Window,
        cx: &mut App,
    ) {
        if let Some(stripe) = self.stripe.take() {
            window.paint_quad(stripe);
        }
        // Before the signs: what is over them gets the mouse first.
        if let Some(slot) = self.slot.take() {
            listen(editor, slot, window);
        }
        for (_, sign) in &mut self.signs {
            sign.paint(window, cx);
        }
    }

    /// After the lines, in the text's area.
    pub(in crate::ui) fn paint_values(&mut self, window: &mut Window, cx: &mut App) {
        for value in self.values.drain(..) {
            window.paint_quad(value.pill);
            value
                .text
                .paint(value.origin, value.height, window, cx)
                .ok();
        }
    }
}
