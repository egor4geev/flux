use gpui::prelude::*;
use gpui::{App, Div, FontWeight, Hsla, IntoElement, div, px};

use crate::base::components as ui;
use crate::base::icons::{IconName, file_icon, folder_icon, icon};
use crate::base::settings::UiStyle;
use crate::base::theme::{self, Theme, UiColors};
use crate::welcome::ui::scenes::{
    CodeLine, LAUNCHPAD_WIDTH, SCENE_HEIGHT, SCENE_TEXT, SCENE_WIDTH, TABS_HEIGHT, TITLE_HEIGHT,
    TreeRow, code_lines, code_lines_marked, opaque, opaque_over,
};

// --- The window ---

/// The launchpad's tools, in its order: what `launchpad_on` counts.
pub const LAUNCHPAD: [IconName; 5] = [
    IconName::Project,
    IconName::Commit,
    IconName::FindInFiles,
    IconName::Terminal,
    IconName::GitLog,
];

/// A launchpad button and the gap between them.
const LAUNCHPAD_BUTTON: f32 = 22.;

const LAUNCHPAD_STEP: f32 = 26.;

const LAUNCHPAD_TOP: f32 = 2.;

/// The middle of the launchpad's button `index` from the top of the picture: where a picture
/// points at it.
pub fn launchpad_center(index: usize) -> f32 {
    1. + TITLE_HEIGHT + LAUNCHPAD_TOP + LAUNCHPAD_STEP * index as f32 + LAUNCHPAD_BUTTON / 2.
}

/// The Flux window drawn small in the theme's colors and the window's look: the title bar with the
/// traffic lights, the project and its branch; the launchpad on the left (`launchpad_on` — the open
/// tool, its place in [`LAUNCHPAD`]); `content` fills the rest (islands made with [`island`]).
pub fn mini_window(
    project: &str,
    branch: &str,
    launchpad_on: Option<usize>,
    content: impl IntoElement,
    cx: &App,
) -> Div {
    mini_window_with(project, branch, launchpad_on.as_slice(), content, cx)
}

/// [`mini_window`] with several tools open (the tree and the terminal).
pub fn mini_window_with(
    project: &str,
    branch: &str,
    open: &[usize],
    content: impl IntoElement,
    cx: &App,
) -> Div {
    let ui = Theme::ui(cx);
    let light = |color: u32| -> Hsla { gpui::rgb(color).into() };
    let lights = div()
        .flex()
        .gap(px(6.))
        .child(div().size(px(9.)).rounded(px(5.)).bg(light(0xff5f57)))
        .child(div().size(px(9.)).rounded(px(5.)).bg(light(0xfebc2e)))
        .child(div().size(px(9.)).rounded(px(5.)).bg(light(0x28c840)));
    let title = div()
        .h(px(TITLE_HEIGHT))
        .flex_none()
        .flex()
        .items_center()
        .gap_2()
        .px(px(10.))
        .child(lights)
        .child(
            div()
                .ml_2()
                .flex()
                .items_center()
                .gap_1()
                .font_weight(FontWeight::SEMIBOLD)
                .child(icon(IconName::Folder, ui.folder).size(px(12.)))
                .child(project.to_string()),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap_1()
                .px(px(6.))
                .py(px(2.))
                .rounded(px(5.))
                .bg(UiColors::tint(ui.violet, 0.14))
                .text_color(ui.violet)
                .text_size(px(SCENE_TEXT - 1.))
                .child(icon(IconName::Branch, ui.violet).size(px(10.)))
                .child(branch.to_string()),
        );
    let launchpad = div()
        .w(px(LAUNCHPAD_WIDTH))
        .flex_none()
        .flex()
        .flex_col()
        .items_center()
        .gap(px(LAUNCHPAD_STEP - LAUNCHPAD_BUTTON))
        .pt(px(LAUNCHPAD_TOP))
        .children(LAUNCHPAD.iter().enumerate().map(|(index, name)| {
            let on = open.contains(&index);
            div()
                .size(px(LAUNCHPAD_BUTTON))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(5.))
                .when(on, |button| button.bg(ui.accent_soft))
                .child(icon(*name, if on { ui.accent_text } else { ui.text_muted }).size(px(13.)))
        }));
    let gap = island_gap(cx);
    div()
        .relative()
        .w(px(SCENE_WIDTH))
        .h(px(SCENE_HEIGHT))
        .flex()
        .flex_col()
        .rounded(px(10.))
        .overflow_hidden()
        .bg(opaque(ui.frame))
        .border_1()
        .border_color(ui.island_border)
        .shadow(ui::popover_shadow(ui))
        .font_family(theme::ui_font())
        .text_size(px(SCENE_TEXT))
        .text_color(ui.foreground)
        .child(title)
        .child(
            div()
                .flex_1()
                .min_h_0()
                .flex()
                .gap(px(gap))
                .pr(px(gap))
                .pb(px(gap))
                .child(launchpad)
                .child(div().flex_1().min_w_0().flex().gap(px(gap)).child(content)),
        )
}

/// The gap between the small window's islands: none in Flat, where panels meet at a line.
pub fn island_gap(cx: &App) -> f32 {
    match ui::style(cx) {
        UiStyle::Islands => 6.,
        UiStyle::Flat => 0.,
    }
}

/// Where the content of [`mini_window`] starts, from the picture's left edge (inside its border).
pub fn content_left(cx: &App) -> f32 {
    LAUNCHPAD_WIDTH + island_gap(cx)
}

/// An island of the small window: rounded with a border in Islands, a plain panel in Flat (a line
/// on its left divides it from the launchpad or the panel before it).
pub fn island(cx: &App) -> Div {
    let ui = Theme::ui(cx);
    match ui::style(cx) {
        UiStyle::Islands => div()
            .relative()
            .rounded(px(8.))
            .bg(opaque(ui.island))
            .border_1()
            .border_color(ui.island_border)
            .overflow_hidden(),
        UiStyle::Flat => div()
            .relative()
            .bg(opaque_over(ui.island, ui.frame))
            .border_l_1()
            .border_t_1()
            .border_color(ui.island_border)
            .overflow_hidden(),
    }
}

/// The project's tree in an island `width` wide: the rows with their icons (the chosen set of file
/// icons), the selected one marked as the tree marks it without focus.
pub fn tree(rows: &[TreeRow], width: f32, cx: &App) -> Div {
    let ui = Theme::ui(cx);
    island(cx)
        .w(px(width))
        .flex_none()
        .py(px(6.))
        .px(px(4.))
        .flex()
        .flex_col()
        .children(rows.iter().map(|row| {
            let icon = match row.folder {
                Some(open) => folder_icon(open, &ui),
                None => file_icon(row.name, &ui),
            };
            div()
                .h(px(21.))
                .pl(px(5. + 11. * row.depth as f32))
                .flex()
                .items_center()
                .gap(px(5.))
                .rounded(px(5.))
                .whitespace_nowrap()
                .when(row.selected, |line| line.bg(ui.list_selected_inactive))
                .child(icon.render().size(px(12.)))
                .child(
                    div()
                        .text_color(row.color.unwrap_or(ui.foreground))
                        .child(row.name.to_string()),
                )
        }))
}

/// An editor: the tab bar with `tabs` (`active` one current) and the lines of code.
pub fn editor_island(
    tabs: &[&str],
    active: usize,
    lines: &[CodeLine],
    first: usize,
    current: Option<usize>,
    cx: &App,
) -> Div {
    island(cx)
        .flex_1()
        .min_w_0()
        .flex()
        .flex_col()
        .child(tab_bar(tabs, active, cx))
        .child(code_lines(lines, first, current, cx))
}

/// [`editor_island`] with a problem underlined: `(line, column, length)` in characters.
pub(in crate::welcome::ui::scenes) fn editor_island_marked(
    tabs: &[&str],
    active: usize,
    lines: &[CodeLine],
    first: usize,
    current: Option<usize>,
    problem: Option<(usize, usize, usize)>,
    cx: &App,
) -> Div {
    island(cx)
        .flex_1()
        .min_w_0()
        .flex()
        .flex_col()
        .child(tab_bar(tabs, active, cx))
        .child(code_lines_marked(lines, first, current, problem, cx))
}

/// The tab bar of an editor: the files' tabs, `active` one current.
pub fn tab_bar(tabs: &[&str], active: usize, cx: &App) -> Div {
    let ui = Theme::ui(cx);
    div()
        .h(px(TABS_HEIGHT))
        .flex_none()
        .px(px(6.))
        .flex()
        .items_center()
        .gap_1()
        .border_b_1()
        .border_color(ui.divider)
        .children(tabs.iter().enumerate().map(|(index, name)| {
            let on = index == active;
            div()
                .h(px(22.))
                .px(px(8.))
                .flex()
                .items_center()
                .gap(px(5.))
                .rounded(px(6.))
                .whitespace_nowrap()
                .when(on, |tab| tab.bg(ui.pressed))
                .text_color(if on { ui.foreground } else { ui.text_muted })
                .child(file_icon(name, &ui).render().size(px(11.)))
                .child(name.to_string())
        }))
}
