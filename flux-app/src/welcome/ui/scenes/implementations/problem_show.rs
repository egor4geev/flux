use gpui::prelude::*;
use gpui::{AnyElement, App, Div, Hsla, IntoElement, div, px};

use crate::base::components as ui;
use crate::base::icons::{IconName, icon};
use crate::base::theme::{self, Theme};
use crate::editor;
use crate::i18n::tr;
use crate::welcome::ui::scenes::{
    COLOR_RS, COLOR_RS_FIRST, PROBLEM_COLUMN, PROBLEM_LINE, PROBLEM_WORD, SCENE_CODE, SCENE_HEIGHT,
    SCENE_LINE_HEIGHT, SCENE_TEXT, TABS_HEIGHT, TITLE_HEIGHT, code_x, code_y, content_left,
    editor_island_marked, mini_window_with, phase, popup,
};

// --- The code understood ---

/// The code understood: before — `parse_short` underlined as a problem and its hover; the show —
/// ⌥↵: the hover goes and the fixes and actions at the caret rise in, the first one selected.
pub(in crate::welcome::ui::scenes) fn problem(progress: f32, cx: &App) -> AnyElement {
    let ui = Theme::ui(cx);
    let fixes = phase(progress, 0.08, 0.32);
    let hover = 1. - phase(progress, 0.0, 0.12);
    let content = editor_island_marked(
        &["color.rs", "lib.rs"],
        0,
        COLOR_RS,
        COLOR_RS_FIRST,
        Some(PROBLEM_LINE),
        Some((PROBLEM_LINE, PROBLEM_COLUMN, PROBLEM_WORD.len())),
        cx,
    );
    let content_left = content_left(cx);
    let word_x = content_left + 1. + code_x(PROBLEM_COLUMN);
    let line_y = TITLE_HEIGHT + 1. + TABS_HEIGHT + code_y(PROBLEM_LINE);
    let mut picture = mini_window_with("palette", "main", &[], content, cx);
    if hover > 0. {
        picture = picture.child(
            problem_hover(cx)
                .absolute()
                .left(px(word_x - 18.))
                .bottom(px(SCENE_HEIGHT - line_y + 4.))
                .opacity(hover),
        );
    }
    if fixes > 0. {
        // The language server's fixes come in its words (English); Claude's actions are Flux's.
        let actions: [Fix; 4] = [
            (
                IconName::Bulb,
                ui.amber,
                vec![("Create function ", false), (PROBLEM_WORD, true)],
            ),
            (
                IconName::Bulb,
                ui.amber,
                vec![
                    ("Import ", false),
                    ("crate::hex::", true),
                    (PROBLEM_WORD, true),
                ],
            ),
            (
                IconName::Claude,
                ui.claude,
                vec![(tr("Fix with Claude"), false)],
            ),
            (
                IconName::Claude,
                ui.claude,
                vec![(tr("Explain with Claude"), false)],
            ),
        ];
        let rows = actions
            .into_iter()
            .enumerate()
            .map(|(index, (name, color, label))| {
                div()
                    .h(px(26.))
                    .px(px(8.))
                    .flex()
                    .items_center()
                    .gap_2()
                    .rounded(px(6.))
                    .text_size(px(12.))
                    .whitespace_nowrap()
                    .when(index == 0, |row| row.bg(ui.list_selected))
                    .child(icon(name, color).size(px(13.)))
                    .child(div().flex().children(label.into_iter().map(|(text, code)| {
                        div()
                            .when(code, |piece| {
                                piece
                                    .font_family(theme::code_font())
                                    .text_size(px(SCENE_CODE))
                            })
                            .child(text.replace(' ', "\u{a0}"))
                    })))
            });
        picture = picture.child(
            popup(cx)
                .absolute()
                .left(px(word_x - 8.))
                .top(px(line_y + SCENE_LINE_HEIGHT + 3. + 8. * (1. - fixes)))
                .w(px(270.))
                .p(px(5.))
                .flex()
                .flex_col()
                .children(rows)
                .opacity(fixes),
        );
    }
    picture.into_any_element()
}

/// A fix in the popup: its icon and color, and its label — pieces of text, `true` for code.
type Fix<'a> = (IconName, Hsla, Vec<(&'a str, bool)>);

/// The hover of the problem: the message, and the keys that fix it.
fn problem_hover(cx: &App) -> Div {
    let ui = Theme::ui(cx);
    let fixes_keys = ui::shortcut_for(&editor::code_actions::ShowContextActions, cx);
    popup(cx)
        .w(px(300.))
        .px(px(10.))
        .py(px(8.))
        .flex()
        .flex_col()
        .gap(px(6.))
        .text_size(px(12.))
        .child(
            div()
                .flex()
                .gap_2()
                .child(icon(IconName::Error, ui.error).size(px(13.)).mt(px(1.)))
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .child("cannot find function\u{a0}")
                        .child(
                            div()
                                .font_family(theme::code_font())
                                .text_size(px(11.5))
                                .child(PROBLEM_WORD),
                        )
                        .child("\u{a0}in this scope"),
                ),
        )
        .children(fixes_keys.map(|keys| {
            div()
                .pl(px(21.))
                .flex()
                .items_center()
                .gap_1p5()
                .text_size(px(SCENE_TEXT))
                .text_color(ui.dim)
                .child(ui::keys(&keys, ui))
                .child(tr("Fixes and Actions"))
        }))
}
