use gpui::prelude::*;
use gpui::{AnyElement, App, Div, Hsla, IntoElement, div, px};

use crate::base::components as ui;
use crate::base::icons::{IconName, icon};
use crate::base::theme::{self, Theme};
use crate::git;
use crate::i18n::tr;
use crate::project::file_tree;
use crate::search::project_search;
use crate::terminal::actions;
use crate::welcome::ui::scenes::{
    COLOR_RS, COLOR_RS_FIRST, LAUNCHPAD_WIDTH, SCENE_TEXT, editor_island, island, island_gap,
    launchpad_center, mini_window_with, opaque, phase, project_rows, tree,
};

// --- The tool windows ---

/// The tool windows: before — the editor alone, the launchpad's icons with their keys beside them;
/// the show — the keys go, the project tree slides in and the terminal rises under the editor
/// with a passing `cargo test`.
pub(in crate::welcome::ui::scenes) fn windows(progress: f32, cx: &App) -> AnyElement {
    let ui = Theme::ui(cx);
    let labels = 1. - phase(progress, 0.0, 0.16);
    let tree_in = phase(progress, 0.1, 0.42);
    let terminal_in = phase(progress, 0.4, 0.72);
    let gap = island_gap(cx);
    let mut open = Vec::new();
    if tree_in > 0.5 {
        open.push(0);
    }
    if terminal_in > 0.5 {
        open.push(3);
    }
    const TREE_WIDTH: f32 = 140.;
    const TERMINAL_HEIGHT: f32 = 112.;
    let tree_width = TREE_WIDTH * tree_in;
    let content = div()
        .flex_1()
        .flex()
        .gap(px(if tree_width > 1. { gap } else { 0. }))
        .when(tree_width > 1., |row| {
            row.child(
                div()
                    .w(px(tree_width))
                    .flex_none()
                    .overflow_hidden()
                    .flex()
                    .child(tree(&project_rows(cx), TREE_WIDTH, cx)),
            )
        })
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(if terminal_in > 0. { gap } else { 0. }))
                .child(editor_island(
                    &["color.rs", "lib.rs"],
                    0,
                    COLOR_RS,
                    COLOR_RS_FIRST,
                    None,
                    cx,
                ))
                .when(terminal_in > 0., |column| {
                    column.child(
                        div()
                            .h(px(TERMINAL_HEIGHT * terminal_in))
                            .flex_none()
                            .overflow_hidden()
                            .flex()
                            .child(terminal_island(TERMINAL_HEIGHT, cx)),
                    )
                }),
        );
    let mut picture = mini_window_with("palette", "main", &open, content, cx);
    if labels > 0. {
        let tools = [
            (ui::shortcut_for(&file_tree::ToggleOpen, cx), tr("Project")),
            (ui::shortcut_for(&git::ToggleCommitWindow, cx), tr("Commit")),
            (
                ui::shortcut_for(&project_search::Toggle, cx),
                tr("Find in Files"),
            ),
            (ui::shortcut_for(&actions::TogglePanel, cx), tr("Terminal")),
            (ui::shortcut_for(&git::ToggleGitWindow, cx), tr("Git")),
        ];
        for (index, (keys, name)) in tools.into_iter().enumerate() {
            let Some(keys) = keys else {
                continue;
            };
            let center = launchpad_center(index);
            picture = picture.child(
                div()
                    .absolute()
                    .left(px(LAUNCHPAD_WIDTH + 4. - 6. * (1. - labels)))
                    .top(px(center - 11.))
                    .h(px(22.))
                    .pl(px(3.))
                    .pr(px(8.))
                    .flex()
                    .items_center()
                    .gap_1p5()
                    .rounded(px(7.))
                    .bg(opaque(ui.elevated))
                    .border_1()
                    .border_color(ui.elevated_border)
                    .shadow(ui::popover_shadow(ui))
                    .text_size(px(SCENE_TEXT))
                    .child(ui::keys(&keys, ui))
                    .child(name)
                    .opacity(labels),
            );
        }
    }
    picture.into_any_element()
}

/// The terminal under the editor: its tab and a `cargo test` that passed, `height` tall.
fn terminal_island(height: f32, cx: &App) -> Div {
    let ui = Theme::ui(cx);
    let theme = Theme::get(cx);
    let terminal = theme.terminal;
    let line = |pieces: Vec<(Hsla, &str)>| {
        div().flex().whitespace_nowrap().children(
            pieces
                .into_iter()
                .map(|(color, text)| div().text_color(color).child(text.to_string())),
        )
    };
    island(cx)
        .h(px(height))
        .flex_1()
        .flex()
        .flex_col()
        .child(
            div()
                .h(px(26.))
                .flex_none()
                .px(px(6.))
                .flex()
                .items_center()
                .gap_1()
                .child(
                    div()
                        .h(px(20.))
                        .px(px(7.))
                        .flex()
                        .items_center()
                        .gap_1()
                        .rounded(px(5.))
                        .bg(ui.pressed)
                        .child(icon(IconName::Terminal, ui.text_muted).size(px(11.)))
                        .child("zsh"),
                )
                .child(div().text_color(ui.dim).child("cargo test")),
        )
        .child(
            div()
                .px(px(10.))
                .flex()
                .flex_col()
                .font_family(theme::code_font())
                .text_size(px(SCENE_TEXT))
                .line_height(px(16.))
                .text_color(terminal.foreground)
                .child(line(vec![
                    (terminal.ansi[2], "~/palette"),
                    (terminal.foreground, " $ cargo test"),
                ]))
                .child(line(vec![(ui.dim, "running 24 tests")]))
                .child(line(vec![
                    (terminal.foreground, "test color::from_hex_short ... "),
                    (terminal.ansi[2], "ok"),
                ]))
                .child(line(vec![
                    (terminal.foreground, "test result: "),
                    (terminal.ansi[2], "ok"),
                    (terminal.foreground, ". 24 passed; 0 failed"),
                ])),
        )
}
