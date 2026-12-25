//! The workspace drawn small in what is chosen now: the theme with the accent and the colors of the
//! code, the look, the density, the fonts, the strips with their tools, the status bar. It takes
//! neither the mouse nor the focus and has nothing that moves.

use gpui::prelude::*;
use gpui::{App, Div, FontWeight, Hsla, SharedString, Window, div, px, relative};

use crate::base::components::{self as ui, Metrics};
use crate::base::icons::{IconName, file_icon, glyph, icon, icon_at};
use crate::base::settings::{self, FirstPanel, ToolZone};
use crate::base::theme::{self, Appearance, Theme, UiColors};
use crate::frame::ui::appearance_settings::code_pieces;
use crate::frame::ui::launchpad::placed_tools;
use crate::frame::ui::settings_look::implementations::tool_steps::known;
use crate::i18n::tr;
use crate::plugins::PluginStore;

/// How much smaller than the window it is drawn.
const SCALE: f32 = 0.82;

const HEIGHT: f32 = 268.;

/// In a window narrower than this it leaves out the search and the branch: there is no room for them.
const NARROW: f32 = 900.;

const TITLE_HEIGHT: f32 = 33.;

/// The side panel: narrower than the real one, there is less to show.
const SIDE_WIDTH: f32 = 164.;

type Piece = (Option<&'static str>, &'static str);

/// The code in it, line by line: (highlight scope, text).
const CODE: &[&[Piece]] = &[
    &[
        (Some("keyword"), "impl "),
        (Some("type"), "Palette"),
        (Some("punctuation.bracket"), " {"),
    ],
    &[(Some("comment"), "    /// The dark colors.")],
    &[
        (Some("keyword"), "    pub fn "),
        (Some("function"), "dark"),
        (Some("punctuation.bracket"), "() -> "),
        (Some("type"), "Self"),
        (Some("punctuation.bracket"), " {"),
    ],
    &[
        (Some("type"), "        Self"),
        (Some("punctuation.bracket"), " {"),
    ],
    &[
        (Some("property"), "            background: "),
        (Some("type"), "Color"),
        (Some("punctuation.delimiter"), "::"),
        (Some("function"), "hex"),
        (Some("punctuation.bracket"), "("),
        (Some("string"), "\"#18191B\""),
        (Some("punctuation.bracket"), "),"),
    ],
    &[
        (Some("property"), "            contrast: "),
        (Some("number"), "4.5"),
        (Some("punctuation.delimiter"), ","),
    ],
    &[(Some("punctuation.bracket"), "        }")],
    &[(Some("punctuation.bracket"), "    }")],
];

/// The workspace as the settings have it now.
pub(in crate::frame::ui::settings_look) fn miniature(
    plugins: &PluginStore,
    window: &Window,
    cx: &App,
) -> Div {
    let narrow = window.viewport_size().width < px(NARROW);
    let theme = Theme::get(cx);
    let ui = theme.ui;
    let metrics = ui::metrics(cx);
    let panels = settings::panels(cx);
    let agents = panels.first == FirstPanel::Agents && crate::agents::enabled(cx);
    let gap = metrics.gap * SCALE;
    let open = match (agents, panels.console) {
        (true, true) => Some("agents"),
        (true, false) => None,
        (false, _) => Some("project"),
    };
    let [left, right] = if panels.strips {
        strips(plugins, open, cx)
    } else {
        Default::default()
    };
    let edges = [left.is_empty(), right.is_empty()];
    let side = match (agents, panels.console) {
        (true, true) => Some(console(&metrics, ui)),
        (true, false) => None,
        (false, _) => Some(project(&metrics, ui)),
    };
    let work = div()
        .flex_1()
        .min_h_0()
        .flex()
        .gap(px(gap))
        .when(edges[0], |work| work.pl(px(gap)))
        .when(edges[1], |work| work.pr(px(gap)))
        .children((!edges[0]).then(|| strip(&left, true, &metrics, gap, ui)))
        .children(side.map(|side| {
            panel(side, false, &metrics, ui)
                .w(px(SIDE_WIDTH))
                .flex_none()
        }))
        .child(
            panel(middle(agents, theme, &metrics), true, &metrics, ui)
                .flex_1()
                .min_w_0(),
        )
        .children((!edges[1]).then(|| strip(&right, false, &metrics, gap, ui)));
    let status = panels.status_bar.then(|| status_bar(&metrics, cx));
    let frame = Hsla { a: 1., ..ui.frame };
    div()
        .relative()
        .w_full()
        .h(px(HEIGHT))
        .rounded(px(ui::RADIUS_LG))
        .bg(frame)
        .border_1()
        .border_color(ui.island_border)
        .text_size(px(theme::TEXT_MD * SCALE))
        .line_height(relative(1.3))
        .text_color(ui.foreground)
        // The frame's glow with the same corners: a child's background isn't clipped by them.
        .child(
            div()
                .absolute()
                .inset_0()
                .rounded(px(ui::RADIUS_LG - 1.))
                .bg(gpui::linear_gradient(
                    135.,
                    gpui::linear_color_stop(ui.frame_glow, 0.),
                    gpui::linear_color_stop(UiColors::tint(ui.frame_glow, 0.), 0.55),
                )),
        )
        .child(
            div()
                .relative()
                .size_full()
                .flex()
                .flex_col()
                .child(title(panels.title_button, narrow, theme))
                .child(work)
                .map(|window| match status {
                    Some(status) => window.child(status),
                    None => window.pb(px(gap)),
                }),
        )
}

/// The icons on the strips, the left one and the right one, from the top down; `true` — of the tool whose
/// panel is open.
fn strips(plugins: &PluginStore, open: Option<&str>, cx: &App) -> [Vec<(SharedString, bool)>; 2] {
    let tools = placed_tools(plugins, cx);
    let known = known(&tools);
    let layout = settings::panels(cx).tools;
    let icons = |zones: [ToolZone; 2]| {
        zones
            .into_iter()
            .flat_map(|zone| layout.arrange(zone, &known))
            .filter_map(|id| tools.iter().find(|tool| tool.id.as_ref() == id))
            .map(|tool| (tool.icon.clone(), Some(tool.id.as_ref()) == open))
            .collect()
    };
    [
        icons([ToolZone::LeftTop, ToolZone::LeftBottom]),
        icons([ToolZone::RightTop, ToolZone::RightBottom]),
    ]
}

/// A panel: an island with its corners, or a part of the flat window with a line at its edge.
fn panel(content: Div, middle: bool, metrics: &Metrics, ui: UiColors) -> Div {
    let flat = metrics.island_radius <= 0.;
    content
        .overflow_hidden()
        .bg(if middle { ui.editor } else { ui.island })
        .border_color(ui.island_border)
        .map(|panel| match (flat, middle) {
            (false, _) => panel.border_1().rounded(px(metrics.island_radius * SCALE)),
            (true, true) => panel.border_y_1(),
            (true, false) => panel.border_y_1().border_r_1(),
        })
}

fn title(button: bool, narrow: bool, theme: &Theme) -> Div {
    let ui = theme.ui;
    let light = |color: Hsla| div().size(px(8.)).rounded(px(4.)).bg(color);
    let mode = match theme.appearance {
        Appearance::Light => IconName::Moon,
        Appearance::Dark => IconName::Sun,
    };
    let small = |name| icon(name, ui.text_muted).size(px(13.));
    let search = div()
        .absolute()
        .left_0()
        .right_0()
        .top_0()
        .bottom_0()
        .flex()
        .items_center()
        .justify_center()
        .child(
            div()
                .w(px(172.))
                .h(px(20.))
                .px(px(8.))
                .flex()
                .items_center()
                .gap(px(5.))
                .rounded(px(6.))
                .bg(ui.input_background)
                .text_color(ui.text_muted)
                .text_size(px(10.5))
                .child(small(IconName::Search).size(px(11.)))
                .child(div().truncate().child(tr("Search files"))),
        );
    div()
        .relative()
        .flex_none()
        .h(px(TITLE_HEIGHT))
        .px(px(11.))
        .flex()
        .items_center()
        .gap(px(6.))
        .children(cfg!(target_os = "macos").then(|| {
            div()
                .flex()
                .gap(px(6.))
                .mr(px(4.))
                .child(light(ui.red))
                .child(light(ui.amber))
                .child(light(ui.green))
        }))
        .child(icon(IconName::Logo, ui.accent).size(px(13.)))
        .child(div().font_weight(FontWeight::SEMIBOLD).child("prism"))
        .when(!narrow, |title| {
            title
                .child(small(IconName::Branch).size(px(12.)))
                .child(div().text_color(ui.text_muted).child("feature/palette"))
        })
        .child(div().flex_1())
        .children(button.then(|| small(IconName::Sidebar)))
        .child(small(mode))
        .child(small(IconName::Settings))
        .children((!narrow).then_some(search))
}

fn strip(
    icons: &[(SharedString, bool)],
    left: bool,
    metrics: &Metrics,
    gap: f32,
    ui: UiColors,
) -> Div {
    let flat = metrics.island_radius <= 0.;
    div()
        .flex_none()
        .w(px(metrics.strip * SCALE - if flat { 0. } else { gap }))
        .h_full()
        .pt(px(if flat { 4. } else { 0. }))
        .flex()
        .flex_col()
        .items_center()
        .gap(px(4.))
        .overflow_hidden()
        .when(flat, |strip| {
            let strip = strip.border_color(ui.island_border).border_y_1();
            if left {
                strip.border_r_1()
            } else {
                strip.border_l_1()
            }
        })
        .children(icons.iter().map(|(path, open)| {
            let open = *open;
            div()
                .flex_none()
                .size(px(metrics.strip_button * SCALE))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(6.))
                .when(open, |tool| tool.bg(ui.accent_soft))
                .child(
                    icon_at(
                        path.clone(),
                        if open { ui.accent_text } else { ui.text_muted },
                    )
                    .size(px(metrics.strip_icon * SCALE)),
                )
        }))
}

/// A row of a list, as tall as the density has it.
fn row(
    mark: impl IntoElement,
    name: &'static str,
    chosen: bool,
    metrics: &Metrics,
    ui: UiColors,
) -> Div {
    div()
        .h(px(metrics.row * SCALE))
        .px(px(6.))
        .flex()
        .items_center()
        .gap(px(6.))
        .rounded(px(5.))
        .when(chosen, |row| row.bg(ui.list_selected))
        .child(mark)
        .child(div().flex_1().min_w_0().truncate().child(name))
}

fn side(heading: &'static str, rows: Vec<Div>) -> Div {
    div()
        .p(px(5.))
        .flex()
        .flex_col()
        .child(
            div()
                .h(px(24.))
                .px(px(6.))
                .flex()
                .items_center()
                .font_weight(FontWeight::SEMIBOLD)
                .child(heading),
        )
        .children(rows)
}

/// The chats, while a project starts with agents.
fn console(metrics: &Metrics, ui: UiColors) -> Div {
    let chat =
        |name, color, title, chosen| row(glyph(name, color, 12.), title, chosen, metrics, ui);
    side(
        tr("Agents"),
        vec![
            chat(IconName::Claude, ui.claude, tr("A dark palette"), true),
            chat(
                IconName::ChatGpt,
                ui.foreground,
                tr("Check the contrast"),
                false,
            ),
            chat(IconName::Gemini, ui.blue, tr("Tests of the parser"), false),
        ],
    )
}

/// The files, while it starts with them.
fn project(metrics: &Metrics, ui: UiColors) -> Div {
    let file = |name: &'static str, chosen| {
        let mark = div().pl(px(12.)).child(small_file(name, &ui));
        row(mark, name, chosen, metrics, ui)
    };
    let folder = icon(IconName::Folder, ui.folder).size(px(12.));
    side(
        tr("Project"),
        vec![
            row(folder, "src", false, metrics, ui),
            file("main.rs", false),
            file("palette.rs", true),
            file("theme.rs", false),
            file("README.md", false),
        ],
    )
}

fn small_file(name: &str, ui: &UiColors) -> Div {
    file_icon(name, ui).render().size(px(12.))
}

/// The middle: a chat with a piece of code in it, or the file.
fn middle(agents: bool, theme: &Theme, metrics: &Metrics) -> Div {
    let ui = theme.ui;
    let tab = |mark: Div, name: &'static str, open: bool| {
        div()
            .h(px(metrics.tab * SCALE))
            .px(px(8.))
            .flex()
            .items_center()
            .gap(px(5.))
            .rounded(px(5.))
            .text_color(if open { ui.accent_text } else { ui.text_muted })
            .when(open, |tab| tab.bg(ui.accent_soft))
            .child(mark)
            .child(name)
    };
    let chat = div().child(glyph(IconName::Claude, ui.claude, 12.));
    let tabs = div()
        .flex_none()
        .h(px(metrics.tab_strip * SCALE))
        .px(px(5.))
        .flex()
        .items_center()
        .gap(px(3.))
        .border_b_1()
        .border_color(ui.divider)
        .when(agents, |tabs| tabs.child(tab(chat, tr("Palette"), true)))
        .child(tab(small_file("palette.rs", &ui), "palette.rs", !agents))
        .when(!agents, |tabs| {
            tabs.child(tab(small_file("theme.rs", &ui), "theme.rs", false))
        });
    let content = if agents {
        div()
            .p(px(10.))
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(
                div().flex().justify_end().child(
                    div()
                        .max_w_full()
                        .truncate()
                        .px(px(9.))
                        .py(px(4.))
                        .rounded(px(8.))
                        .bg(ui.list_selected_inactive)
                        .child(tr("Make a dark palette for Prism")),
                ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .rounded(px(7.))
                    .border_1()
                    .border_color(ui.divider)
                    .child(
                        div()
                            .h(px(23.))
                            .px(px(9.))
                            .flex()
                            .items_center()
                            .gap(px(5.))
                            .text_color(ui.text_muted)
                            .border_b_1()
                            .border_color(ui.divider)
                            .child(small_file("palette.rs", &ui))
                            .child("palette.rs"),
                    )
                    .child(code(theme, false).px(px(10.)).py(px(5.))),
            )
    } else {
        code(theme, true).py(px(6.))
    };
    div()
        .flex()
        .flex_col()
        .child(tabs)
        .child(div().flex_1().min_h_0().overflow_hidden().child(content))
}

/// The code with its font, size and height of lines; in the editor also the numbers of lines and the
/// current one.
fn code(theme: &Theme, numbered: bool) -> Div {
    const CURRENT: usize = 2;
    let ui = theme.ui;
    let height = theme::line_height() * SCALE;
    div()
        .flex()
        .flex_col()
        .font_family(theme::code_font())
        .text_size(px(theme::font_size() * SCALE))
        .line_height(px(height))
        .children(CODE.iter().enumerate().map(|(index, line)| {
            div()
                .h(px(height))
                .flex()
                .whitespace_nowrap()
                .overflow_hidden()
                .when(numbered, |row| {
                    row.when(index == CURRENT, |row| row.bg(ui.current_line))
                        .child(
                            div()
                                .flex_none()
                                .w(px(30.))
                                .pr(px(10.))
                                .text_right()
                                .text_color(ui.dim)
                                .child((index + 1).to_string()),
                        )
                })
                .children(code_pieces(theme, line))
        }))
}

/// The indicators in it: those that are on and have something to say in any project.
fn status_bar(metrics: &Metrics, cx: &App) -> Div {
    let ui = Theme::ui(cx);
    let shown = |id: &str| settings::status_shown(id, cx);
    let small = |name| icon(name, ui.text_muted).size(px(11.));
    let sign = |name, text: &'static str| {
        div()
            .flex()
            .items_center()
            .gap(px(3.))
            .child(small(name))
            .child(text)
    };
    let text = |id: &str, text: &'static str| shown(id).then(|| div().child(text));
    div()
        .flex_none()
        .h(px(metrics.status_bar * SCALE))
        .px(px(12.))
        .flex()
        .items_center()
        .gap(px(9.))
        .text_size(px(9.5))
        .text_color(ui.text_muted)
        .children(shown("branch").then(|| sign(IconName::Branch, "feature/palette")))
        .children(shown("problems").then(|| {
            div()
                .flex()
                .gap(px(5.))
                .child(sign(IconName::Error, "0"))
                .child(sign(IconName::Warning, "0"))
        }))
        .child(div().flex_1())
        .children(text("position", "3:17"))
        .children(text("encoding", "UTF-8"))
        .children(text("line_ending", "LF"))
        .children(text("language", "Rust"))
        .children(shown("notifications").then(|| small(IconName::Bell)))
}
