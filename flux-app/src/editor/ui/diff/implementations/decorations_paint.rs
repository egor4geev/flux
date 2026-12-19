use gpui::Window;

use crate::editor::ui::diff::DecorationsPaint;

impl DecorationsPaint {
    /// Line backgrounds and boundaries: under the current line and the gutter numbers.
    pub fn paint_lines(&mut self, window: &mut Window) {
        for quad in self.lines.drain(..) {
            window.paint_quad(quad);
        }
    }

    /// Word backgrounds: under the selection and the text.
    pub fn paint_words(&mut self, window: &mut Window) {
        for quad in self.words.drain(..) {
            window.paint_quad(quad);
        }
    }
}
