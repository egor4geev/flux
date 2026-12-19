use gpui::{Font, Pixels};

use crate::editor::model::wrap::Widths;

impl Widths {
    pub(in crate::editor::model::wrap) fn width(&mut self, c: char) -> f32 {
        match self {
            Widths::Font(measure) => measure.width(c),
            #[cfg(test)]
            Widths::Fixed => {
                crate::editor::model::wrap::implementations::line_wrapping::tests::width_of(c)
            }
        }
    }

    /// Printable ASCII characters are all as wide as a space.
    pub(in crate::editor::model::wrap) fn monospace(&self) -> bool {
        match self {
            Widths::Font(measure) => measure.monospace,
            #[cfg(test)]
            Widths::Fixed => true,
        }
    }

    pub(in crate::editor::model::wrap) fn is_for(&self, font: &Font, font_size: Pixels) -> bool {
        match self {
            Widths::Font(measure) => measure.is_for(font, font_size),
            #[cfg(test)]
            Widths::Fixed => true,
        }
    }
}
