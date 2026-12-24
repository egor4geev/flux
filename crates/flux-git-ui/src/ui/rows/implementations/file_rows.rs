use flux_git::FileStatus;
use gpui::prelude::*;
use gpui::{Div, Stateful, div, px};

use crate::ui::rows::{FileLine, INDENT, SMALL, stats, status_mark};
use flux_base::icons::file_icon;
use flux_base::theme::UiColors;

/// The narrowest a name gets: the folder after it gives way first.
const NAME: f32 = 48.;

/// Fills `row` with a file: its checkbox, icon, name (struck out when the file is deleted), folder, the lines changed and
/// the letter of its status.
pub(crate) fn file(row: Stateful<Div>, line: FileLine, ui: UiColors) -> Stateful<Div> {
    let deleted = line.status == FileStatus::Deleted;
    let name = div()
        .flex_shrink()
        .min_w(px(NAME))
        .truncate()
        .when(deleted, |name| {
            name.line_through().text_color(ui.text_muted)
        })
        .child(line.name.clone());
    let dir = line.dir.map(|dir| {
        div()
            // It gives way before the name does.
            .flex_1()
            .min_w_0()
            .truncate()
            .text_size(px(SMALL))
            .text_color(ui.text_muted)
            .child(dir)
    });
    let bare = dir.is_none();
    row.when(line.indent > 0, |row| {
        row.child(div().flex_none().w(px(line.indent as f32 * INDENT - 7.)))
    })
    .children(line.check)
    .child(
        file_icon(&line.name, &ui)
            .render()
            .size(px(15.))
            .flex_none(),
    )
    .child(name)
    .children(dir)
    .when(bare, |row| row.child(div().flex_1()))
    .children(line.stats.map(|lines| stats(lines, ui)))
    .child(status_mark(line.status, ui))
}
