//! The rows of the dialog: sections, commits, files; moving within them.

use flux_git::{CommitInfo, FileStatus};
use gpui::prelude::*;
use gpui::{ClickEvent, Context, Div, SharedString, div, px};

use crate::base::components::{self as ui, RADIUS_SM};
use crate::base::icons::file_icon;
use crate::base::theme::{self, UiColors};
use crate::git;
use crate::git::push_dialog::age;
use crate::git::ui::compare::{Changed, CommitRow, CompareDialog};
use crate::i18n::trf;

const ROW_HEIGHT: f32 = 28.;

/// The commit list's rows: a header and the commits of each side.
pub(in crate::git::ui::compare) fn commit_rows(ahead: usize, behind: usize) -> Vec<CommitRow> {
    let mut rows = vec![CommitRow::Header(true)];
    rows.extend((0..ahead).map(|at| CommitRow::Commit(true, at)));
    rows.push(CommitRow::Header(false));
    rows.extend((0..behind).map(|at| CommitRow::Commit(false, at)));
    rows
}

/// `at + step`, kept within `0..len`.
pub(in crate::git::ui::compare) fn step_within(at: usize, step: isize, len: usize) -> usize {
    (at as isize + step).clamp(0, len.saturating_sub(1) as isize) as usize
}

/// A section's header in the commit list: "In feature/x, not in main · 2".
pub(in crate::git::ui::compare) fn section_row(
    label: String,
    count: usize,
    ui: UiColors,
) -> impl IntoElement {
    div()
        .h(px(ROW_HEIGHT))
        .px_3()
        .flex()
        .items_center()
        .gap_2()
        .child(ui::section_label(label, ui))
        .child(
            div()
                .text_size(px(theme::TEXT_SM))
                .text_color(ui.dim)
                .child(count.to_string()),
        )
}

/// A commit: a dot, the summary, the short hash, the author and how long ago.
pub(in crate::git::ui::compare) fn commit_row(
    index: usize,
    commit: &CommitInfo,
    selected: bool,
    focused: bool,
    now: i64,
    ui: UiColors,
    cx: &mut Context<CompareDialog>,
) -> impl IntoElement {
    div().px_1().child(
        div()
            .id(("compare-commit", index))
            .h(px(ROW_HEIGHT))
            .px_2()
            .flex()
            .items_center()
            .gap_2()
            .rounded(px(RADIUS_SM))
            .cursor_pointer()
            .map(|row| match (selected, focused) {
                (true, true) => row.bg(ui.list_selected),
                (true, false) => row.bg(ui.list_selected_inactive),
                _ => row.hover(move |style| style.bg(ui.hover)),
            })
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.in_commit_files = false;
                this.select_commit(index, cx);
            }))
            .child(div().flex_none().size(px(7.)).rounded(px(4.)).bg(ui.accent))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .child(commit.summary.clone()),
            )
            .child(
                div()
                    .flex_none()
                    .font_family(theme::code_font())
                    .text_size(px(theme::TEXT_SM))
                    .text_color(ui.dim)
                    .child(commit.short.clone()),
            )
            .child(
                div()
                    .flex_none()
                    .text_size(px(theme::TEXT_SM))
                    .text_color(ui.dim)
                    .child(format!("{}, {}", commit.author, age(now, commit.time))),
            ),
    )
}

/// A file: its icon, its name in the color of its change, its directory dimmed (a rename — where it
/// came from).
pub(in crate::git::ui::compare) fn file_row(
    id: impl Into<gpui::ElementId>,
    file: &Changed,
    selected: bool,
    focused: bool,
    ui: UiColors,
) -> gpui::Stateful<Div> {
    let (dir, name) = match file.path.rsplit_once('/') {
        Some((dir, name)) => (
            Some(flux_platform::PathStyle::NATIVE.native(dir).into_owned()),
            name.to_string(),
        ),
        None => (None, file.path.clone()),
    };
    let detail: Option<SharedString> = match (file.status, &file.orig_path) {
        (FileStatus::Renamed, Some(orig)) => Some(trf("← {0}", &[orig]).into()),
        _ => dir.map(Into::into),
    };
    div()
        .id(id)
        .h(px(ROW_HEIGHT - 2.))
        .px_2()
        .flex()
        .items_center()
        .gap_1p5()
        .rounded(px(RADIUS_SM))
        .whitespace_nowrap()
        .cursor_pointer()
        .map(|row| match (selected, focused) {
            (true, true) => row.bg(ui.list_selected),
            (true, false) => row.bg(ui.list_selected_inactive),
            _ => row.hover(move |style| style.bg(ui.hover)),
        })
        .child(file_icon(&name, &ui).render().size(px(14.)))
        .child(
            div()
                .min_w_0()
                .truncate()
                .text_color(git::status_color(file.status, &ui))
                .when(file.status == FileStatus::Deleted, |name| {
                    name.line_through()
                })
                .child(name),
        )
        .children(detail.map(|detail| {
            div()
                .min_w_0()
                .truncate()
                .text_size(px(theme::TEXT_SM))
                .text_color(ui.dim)
                .child(detail)
        }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commit_rows_have_a_header_per_side() {
        assert_eq!(
            commit_rows(2, 1),
            vec![
                CommitRow::Header(true),
                CommitRow::Commit(true, 0),
                CommitRow::Commit(true, 1),
                CommitRow::Header(false),
                CommitRow::Commit(false, 0),
            ]
        );
        assert_eq!(step_within(0, -1, 3), 0);
        assert_eq!(step_within(2, 1, 3), 2);
        assert_eq!(step_within(1, 1, 3), 2);
    }
}
