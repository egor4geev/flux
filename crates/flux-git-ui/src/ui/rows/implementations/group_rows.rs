use gpui::prelude::*;
use gpui::{Div, FontWeight, Stateful, div, px};

use crate::ui::rows::{GroupLine, INDENT, SMALL};
use flux_base::icons;
use flux_base::theme::UiColors;

/// Fills `row` with a node: its checkbox, chevron, icon, name and count.
pub(crate) fn group(row: Stateful<Div>, line: GroupLine, ui: UiColors) -> Stateful<Div> {
    let quiet = |text: gpui::SharedString| {
        div()
            .text_size(px(SMALL))
            .text_color(ui.text_muted)
            .child(text)
    };
    row.when(line.indent > 0, |row| {
        row.child(div().flex_none().w(px(line.indent as f32 * INDENT - 7.)))
    })
    .children(line.check)
    .child(
        icons::chevron(line.openness, ui.text_muted)
            .size(px(12.))
            .flex_none(),
    )
    .children(line.icon)
    .child(
        div()
            .min_w_0()
            .truncate()
            .when(line.strong, |name| name.font_weight(FontWeight::SEMIBOLD))
            .when(!line.strong, |name| name.text_color(ui.text_soft))
            .child(line.name),
    )
    .children(
        line.count
            .map(|count| quiet(count.to_string().into()).flex_none()),
    )
    .children(line.detail.map(|detail| quiet(detail).min_w_0().truncate()))
}
