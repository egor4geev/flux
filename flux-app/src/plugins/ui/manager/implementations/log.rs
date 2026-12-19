use crate::plugins::model::manager::clock;
use flux_plugin::log::{Level, LogLine};
use gpui::prelude::*;
use gpui::{AnyElement, div, px};

use crate::base::theme::{self, UiColors};

/// A line of the log, in the code font.
const LOG_LINE_HEIGHT: f32 = 18.;

/// A line of the log: the time, the level, the text.
pub(in crate::plugins::ui::manager) fn log_line(line: &LogLine, ui: UiColors) -> AnyElement {
    let (level, color) = match line.level {
        Level::Debug => ("DEBUG", ui.dim),
        Level::Info => ("INFO", ui.text_muted),
        Level::Warn => ("WARN", ui.warning),
        Level::Error => ("ERROR", ui.error),
    };
    div()
        .h(px(LOG_LINE_HEIGHT))
        .flex()
        .items_center()
        .gap_2()
        .font_family(theme::code_font())
        .text_size(px(theme::TEXT_XS + 1.))
        .whitespace_nowrap()
        .child(div().flex_none().text_color(ui.dim).child(clock(line.time)))
        .child(div().flex_none().w(px(40.)).text_color(color).child(level))
        .child(
            div()
                .min_w_0()
                .text_color(if line.level == Level::Error {
                    ui.error
                } else {
                    ui.foreground
                })
                .child(line.text.clone()),
        )
        .into_any_element()
}
