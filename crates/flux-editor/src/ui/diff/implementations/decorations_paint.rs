use gpui::Window;

use crate::ui::diff::DecorationsPaint;

impl DecorationsPaint {
    /// Line backgrounds, empty rows and boundaries: under the current line and the gutter numbers.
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

    /// What makes lines quiet: over the text and the numbers.
    pub fn paint_veils(&mut self, window: &mut Window) {
        for quad in self.veils.drain(..) {
            window.paint_quad(quad);
        }
    }
}
