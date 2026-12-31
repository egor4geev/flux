use flux_term::TermSize;
use gpui::{Pixels, Size, Window, font, px};

use crate::ui::element::{Metrics, run};
use flux_base::theme;

impl Metrics {
    pub(crate) fn new(window: &Window) -> Self {
        let font = font(theme::code_font());
        let font_size = px(theme::terminal_font_size());
        let line_height = px(theme::terminal_line_height());
        let text_system = window.text_system().clone();
        let cell_width = text_system
            .em_advance(text_system.resolve_font(&font), font_size)
            .unwrap_or(px(8.));
        // The same baseline the text gets when a line is painted in a row of this height.
        let reference = text_system.shape_line("M".into(), font_size, &[run(&font, 1)], None);
        let ascent = reference.ascent;
        let descent = reference.descent;
        let baseline = (line_height - ascent - descent) / 2. + ascent;
        Self {
            font,
            font_size,
            cell_width,
            line_height,
            underline: baseline + descent * 0.618,
            strike: baseline - ascent * 0.3,
        }
    }

    /// The columns and rows that fit into `size`.
    pub(crate) fn grid(&self, size: Size<Pixels>) -> TermSize {
        let columns = ((size.width / self.cell_width).floor() as usize).max(2);
        let rows = ((size.height / self.line_height).floor() as usize).max(1);
        TermSize {
            columns: columns.min(u16::MAX as usize) as u16,
            rows: rows.min(u16::MAX as usize) as u16,
            cell_width: f32::from(self.cell_width).round() as u16,
            cell_height: f32::from(self.line_height).round() as u16,
        }
    }
}
