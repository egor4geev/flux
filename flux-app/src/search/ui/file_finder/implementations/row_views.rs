use std::ops::Range;

use flux_board::gallery::{GalleryMatch, SavedBoardSummary, data_freshness, now_unix_seconds};
use flux_git::FileStatus;
use gpui::prelude::*;
use gpui::{AnyElement, FontWeight, HighlightStyle, StyledText, div, px};

use crate::base::components as ui;
use crate::base::icons::{file_icon, icon};
use crate::base::picker::highlighted_text;
use crate::base::theme::{self, UiColors};
use crate::git::status_color;
use crate::i18n::tr;
use crate::search::model::file_finder::elide_middle;
use crate::search::ui::file_finder::PathRow;

/// The widths a row is measured with, to cut its folder: a character of the name and of the folder,
/// a tag, and the icon with the gaps.
const NAME_CHAR: f32 = 6.9;

const DIR_CHAR: f32 = 6.3;

const TAG: f32 = 82.;

const REST: f32 = 78.;

/// A file: its icon, name and folder with the matched characters, whether it is open, and what Git
/// says of it. `width` is the list's.
pub(in crate::search::ui::file_finder) fn file_row(
    row: PathRow,
    open: bool,
    status: Option<FileStatus>,
    width: f32,
    ui: UiColors,
) -> AnyElement {
    let tags = usize::from(open) + usize::from(status.is_some());
    let name = row.name.chars().count() as f32 * NAME_CHAR;
    let room = width - REST - name - tags as f32 * TAG;
    let (dir, dir_positions) = elide_middle(
        &row.dir,
        &row.dir_positions,
        (room / DIR_CHAR).max(0.) as usize,
    );
    let name_color = status.map_or(ui.foreground, |status| status_color(status, &ui));
    div()
        .w_full()
        .flex()
        .items_center()
        .gap(px(9.))
        .whitespace_nowrap()
        .child(file_icon(&row.name, &ui).render().flex_none())
        .child(
            div()
                .flex_shrink()
                .min_w(px(60.))
                .truncate()
                .text_color(name_color)
                .child(highlighted_text(
                    row.name,
                    &row.name_positions,
                    ui.match_text,
                )),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .overflow_hidden()
                .text_size(px(theme::TEXT_SM))
                .text_color(ui.text_muted)
                .child(highlighted_text(dir, &dir_positions, ui.match_text)),
        )
        .children(open.then(|| ui::tag(tr("opened"), ui)))
        .children(status.map(|status| {
            let color = status_color(status, &ui);
            ui::tag(status_word(status), ui)
                .bg(UiColors::tint(color, 0.12))
                .text_color(color)
        }))
        .into_any_element()
}

fn status_word(status: FileStatus) -> &'static str {
    match status {
        FileStatus::Modified | FileStatus::TypeChanged => tr("modified"),
        FileStatus::Added => tr("added"),
        FileStatus::Deleted => tr("removed"),
        FileStatus::Renamed => tr("renamed"),
        FileStatus::Untracked => tr("unversioned"),
        FileStatus::Conflicted => tr("in conflict"),
    }
}

/// Gallery hits use byte ranges, including when case folding changes the character count.
fn board_text(text: &str, range: Option<Range<usize>>, ui: UiColors) -> StyledText {
    let style = HighlightStyle {
        color: Some(ui.match_text),
        background_color: Some(ui.accent_soft),
        ..Default::default()
    };
    StyledText::new(text.replace(['\n', '\r', '\t'], " ")).with_highlights(
        range
            .into_iter()
            .filter(|r| text.get(r.clone()).is_some())
            .map(|r| (r, style)),
    )
}

pub(in crate::search::ui::file_finder) fn board_row(
    board: &SavedBoardSummary,
    hit: &GalleryMatch,
    ui: UiColors,
) -> AnyElement {
    let scope = if board.is_shared() {
        tr("All projects")
    } else {
        &board.project_name
    };
    let detail = if let Some(snippet) = &hit.snippet {
        let mut text = format!("{scope} · ");
        if snippet.prefix_ellipsis {
            text.push('…');
        }
        let offset = text.len();
        text.push_str(&snippet.text);
        if snippet.suffix_ellipsis {
            text.push('…');
        }
        let range = &snippet.match_range;
        board_text(&text, Some(offset + range.start..offset + range.end), ui)
    } else {
        let mut meta = format!("{} · {scope}", board.category.label());
        if let Some(date) = data_freshness(board.data_at_unix, now_unix_seconds()) {
            meta.push_str(" · ");
            meta.push_str(&date.label);
        }
        board_text(&meta, None, ui)
    };
    div()
        .w_full()
        .flex()
        .items_center()
        .gap(px(10.))
        .whitespace_nowrap()
        .child(
            div()
                .flex_none()
                .w(px(42.))
                .h(px(30.))
                .rounded(px(6.))
                .bg(ui.accent_soft)
                .flex()
                .items_center()
                .justify_center()
                .child(icon(board.category.icon(), ui.accent_text).size(px(17.))),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .child(
                    div()
                        .truncate()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(ui.foreground)
                        .line_height(px(19.))
                        .child(board_text(&board.title, hit.title_match.clone(), ui)),
                )
                .child(
                    div()
                        .truncate()
                        .text_size(px(theme::TEXT_SM))
                        .text_color(ui.text_muted)
                        .line_height(px(16.))
                        .child(detail),
                ),
        )
        .child(
            div()
                .flex_none()
                .text_size(px(theme::TEXT_SM))
                .text_color(ui.text_muted)
                .child(tr("Full Screen")),
        )
        .into_any_element()
}
