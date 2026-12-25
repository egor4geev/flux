use gpui::prelude::*;
use gpui::{Div, Stateful, div, px};

use crate::model::log::view::format_time;
use crate::ui::rows::{CommitText, SMALL};
use flux_base::theme::{self, UiColors};

/// Fills a tall `row` with a commit in two lines: "message" over "8e0b0d1 · Alex Frost · Today 16:45"; `detail` — what
/// else to say of it there.
pub(crate) fn commit_lines(
    row: Stateful<Div>,
    commit: CommitText,
    detail: Option<String>,
    now: i64,
    ui: UiColors,
) -> Stateful<Div> {
    let when = format_time(now, commit.time);
    let words = match detail {
        Some(detail) => format!("· {} · {when} · {detail}", commit.author),
        None => format!("· {} · {when}", commit.author),
    };
    row.child(
        div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(px(2.))
            .child(div().truncate().child(commit.summary.to_string()))
            .child(
                div()
                    .flex()
                    .gap_1()
                    .text_size(px(SMALL))
                    .text_color(ui.text_muted)
                    .child(
                        div()
                            .flex_none()
                            .font_family(theme::code_font())
                            .child(commit.short.to_string()),
                    )
                    .child(div().min_w_0().truncate().child(words)),
            ),
    )
}
