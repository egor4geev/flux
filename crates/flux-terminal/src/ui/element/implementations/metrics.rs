use gpui::{Window, font, px};

use crate::ui::element::{Metrics, run};
use flux_base::theme;

impl Metrics {
    pub(in crate::ui::element) fn new(window: &Window) -> Self {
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
}
