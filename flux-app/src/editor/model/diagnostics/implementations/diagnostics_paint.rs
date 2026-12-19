use gpui::{Hsla, UnderlineStyle, Window, px};

use crate::editor::model::diagnostics::{DiagnosticsPaint, UNDERLINE_THICKNESS};

impl DiagnosticsPaint {
    /// Under the content mask of the text area, after the text: the waves sit under the glyphs.
    pub fn paint_underlines(&mut self, window: &mut Window) {
        for (origin, width, color) in self.underlines.drain(..) {
            window.paint_underline(
                origin,
                width,
                &UnderlineStyle {
                    thickness: px(UNDERLINE_THICKNESS),
                    color: Some(color),
                    wavy: true,
                },
            );
        }
    }

    /// The color of a visible line's number, if a problem starts on the line.
    pub fn number_color(&self, line: usize) -> Option<Hsla> {
        *self.numbers.get(line.checked_sub(self.first_line)?)?
    }
}
