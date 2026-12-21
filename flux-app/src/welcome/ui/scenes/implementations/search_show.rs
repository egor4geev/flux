use gpui::prelude::*;
use gpui::{AnyElement, App, Div, FontWeight, IntoElement, div, px};

use crate::base::components as ui;
use crate::base::icons::{IconName, file_icon, icon};
use crate::base::theme::{Theme, UiColors};
use crate::i18n::{tr, trn};
use crate::welcome::ui::scenes::{
    COLOR_RS, COLOR_RS_FIRST, SCENE_TEXT, SCENE_WIDTH, TITLE_HEIGHT, editor_island, island_gap,
    mini_window_with, opaque, opaque_over, phase, popup, project_rows, ring, tree,
};

// --- Everything from the keyboard ---

/// The files of the project the search popup knows, with what ⌘P shows before anything is typed
/// (the recent ones, in this order).
const SEARCH_FILES: &[(&str, &str)] = &[
    ("color.rs", "src"),
    ("lib.rs", "src"),
    ("theme.rs", "src"),
    ("colors.toml", "assets/themes"),
    ("color_tests.rs", "tests"),
    ("Cargo.lock", ""),
    ("Cargo.toml", ""),
    ("README.md", ""),
];

/// The recent files: what the popup lists before anything is typed.
const RECENT_FILES: usize = 6;

/// What the picture types into the popup.
const QUERY: &str = "col";

/// Everything from the keyboard: before — the editor with the tree; the show — the window dims a
/// little, the ⌘P popup rises in with the recent files, "col" is typed letter by letter and the
/// list narrows to the files that match, color.rs first.
pub(in crate::welcome::ui::scenes) fn search(progress: f32, cx: &App) -> AnyElement {
    let ui = Theme::ui(cx);
    let appear = phase(progress, 0.0, 0.22);
    // A letter every 0.15 of the show after the popup is in.
    let typed = ((progress - 0.3) / 0.15)
        .floor()
        .clamp(-1., QUERY.len() as f32 - 1.) as isize
        + 1;
    let query = &QUERY[..typed as usize];
    let content = div()
        .flex_1()
        .flex()
        .gap(px(island_gap(cx)))
        .child(tree(&project_rows(cx), 150., cx))
        .child(editor_island(
            &["color.rs", "lib.rs"],
            0,
            COLOR_RS,
            COLOR_RS_FIRST,
            Some(3),
            cx,
        ));
    let mut picture = mini_window_with("palette", "main", &[0], content, cx);
    if appear > 0. {
        picture = picture
            .child(
                div()
                    .absolute()
                    .top(px(TITLE_HEIGHT))
                    .left_0()
                    .right_0()
                    .bottom_0()
                    .bg(UiColors::tint(opaque(ui.frame), 0.38 * appear)),
            )
            .child(
                search_popup(query, cx)
                    .absolute()
                    .left(px((SCENE_WIDTH - SEARCH_POPUP_WIDTH) / 2.))
                    .top(px(TITLE_HEIGHT + 12. + 10. * (1. - appear)))
                    .opacity(appear),
            );
    }
    picture.into_any_element()
}

const SEARCH_POPUP_WIDTH: f32 = 380.;

/// The ⌘P popup with `query` typed: the field, the matching files (the letters that match
/// highlighted, the first selected), the footer with the count and the keys.
fn search_popup(query: &str, cx: &App) -> Div {
    let ui = Theme::ui(cx);
    let matches: Vec<(&str, &str, Vec<usize>)> = if query.is_empty() {
        SEARCH_FILES[..RECENT_FILES]
            .iter()
            .map(|(name, dir)| (*name, *dir, Vec::new()))
            .collect()
    } else {
        SEARCH_FILES
            .iter()
            .filter_map(|(name, dir)| Some((*name, *dir, fuzzy(name, query)?)))
            .collect()
    };
    let count = matches.len();
    let field = div()
        .h(px(32.))
        .px(px(10.))
        .flex()
        .items_center()
        .gap_2()
        .rounded(px(8.))
        .bg(opaque_over(ui.input_background, ui.elevated))
        .border_1()
        .border_color(ui.focus_border)
        .shadow(ring(ui))
        .child(icon(IconName::Search, ui.text_muted).size(px(13.)))
        .child(
            div()
                .flex()
                .items_center()
                .text_size(px(12.5))
                .child(query.to_string())
                .child(div().ml(px(1.)).w(px(1.5)).h(px(14.)).bg(ui.cursor)),
        )
        .child(div().flex_1());
    let rows = matches
        .iter()
        .enumerate()
        .map(|(index, (name, dir, marks))| {
            let selected = index == 0;
            div()
                .h(px(28.))
                .px(px(8.))
                .flex()
                .items_center()
                .gap_2()
                .rounded(px(6.))
                .when(selected, |row| row.bg(ui.list_selected))
                .child(file_icon(name, &ui).render().size(px(14.)))
                .child(highlighted(name, marks, ui))
                .child(
                    div()
                        .text_size(px(SCENE_TEXT))
                        .text_color(ui.dim)
                        .child(dir.to_string()),
                )
        });
    let footer = div()
        .mt_1()
        .pt(px(7.))
        .px(px(6.))
        .flex()
        .items_center()
        .gap_3()
        .border_t_1()
        .border_color(ui.divider)
        .text_size(px(SCENE_TEXT))
        .text_color(ui.dim)
        .child(format!(
            "{count} {}",
            trn(SEARCH_FILES.len(), "of {n} file", "of {n} files")
        ))
        .child(div().flex_1())
        .child(small_hint("↑↓", tr("navigate"), ui))
        .child(small_hint("↵", tr("open"), ui));
    popup(cx)
        .w(px(SEARCH_POPUP_WIDTH))
        .p(px(8.))
        .flex()
        .flex_col()
        .gap_1()
        .child(field)
        .child(div().mt_1().flex().flex_col().children(rows))
        .child(footer)
}

/// Where the letters of `query` are found in `name`, in order (a subsequence, case-insensitive),
/// as the file search matches: `None` — it doesn't match.
fn fuzzy(name: &str, query: &str) -> Option<Vec<usize>> {
    let mut found = Vec::new();
    let mut letters = query.chars().map(|c| c.to_ascii_lowercase()).peekable();
    for (index, c) in name.chars().enumerate() {
        match letters.peek() {
            Some(letter) if c.to_ascii_lowercase() == *letter => {
                found.push(index);
                letters.next();
            }
            Some(_) => {}
            None => break,
        }
    }
    letters.peek().is_none().then_some(found)
}

/// A name with the letters at `marks` in the accent, as the pickers highlight a match.
fn highlighted(name: &str, marks: &[usize], ui: UiColors) -> Div {
    let mut runs: Vec<(bool, String)> = Vec::new();
    for (index, c) in name.chars().enumerate() {
        let on = marks.contains(&index);
        match runs.last_mut() {
            Some((last_on, text)) if *last_on == on => text.push(c),
            _ => runs.push((on, c.to_string())),
        }
    }
    div()
        .flex()
        .flex_none()
        .text_size(px(12.5))
        .children(runs.into_iter().map(|(on, text)| {
            div()
                .when(on, |run| {
                    run.text_color(ui.accent_text)
                        .font_weight(FontWeight::SEMIBOLD)
                })
                .child(text)
        }))
}

/// A key and what it does, small, for the footers of the pictures' popups.
fn small_hint(keys: &str, label: &str, ui: UiColors) -> Div {
    div()
        .flex()
        .items_center()
        .gap_1()
        .child(ui::keys(keys, ui))
        .child(label.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_query_matches_as_the_file_search_does() {
        assert_eq!(fuzzy("color.rs", "col"), Some(vec![0, 1, 2]));
        assert_eq!(fuzzy("Cargo.lock", "col"), Some(vec![0, 4, 6]));
        assert_eq!(fuzzy("lib.rs", "col"), None);
        // Five of the eight files match "col": the list the picture ends with.
        let matching = SEARCH_FILES
            .iter()
            .filter(|(name, _)| fuzzy(name, QUERY).is_some())
            .count();
        assert_eq!(matching, 5);
    }
}
