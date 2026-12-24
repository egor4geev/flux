use gpui::prelude::*;
use gpui::{Div, SharedString, Stateful, div, px};

use crate::ui::rows::{CommitLine, SMALL};
use flux_base::icons::{IconName, icon};
use flux_base::theme::{self, UiColors};

/// Fills `row` with a commit: its hash (or sign), subject, author and age.
pub(crate) fn commit(row: Stateful<Div>, line: &CommitLine, ui: UiColors) -> Stateful<Div> {
    let quiet = |text: SharedString| {
        div()
            .flex_none()
            .max_w(px(160.))
            .truncate()
            .text_size(px(SMALL))
            .text_color(ui.text_muted)
            .child(text)
    };
    let sign = if line.short.is_empty() {
        icon(IconName::Commit, ui.text_muted)
            .size(px(15.))
            .flex_none()
            .into_any_element()
    } else {
        quiet(line.short.clone())
            .font_family(theme::code_font())
            .into_any_element()
    };
    row.child(sign)
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .child(line.summary.clone()),
        )
        .children(line.author.clone().map(quiet))
        .children(line.age.clone().map(quiet))
}
