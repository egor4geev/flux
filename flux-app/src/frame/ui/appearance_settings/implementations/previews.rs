use gpui::prelude::*;
use gpui::{Div, FontWeight, Hsla, div, px};

use crate::base::icons::FileIcon;
use crate::base::settings::UiStyle;
use crate::base::theme::{self, Theme, UiColors};
use crate::base::{components as ui, icon_themes};

const PREVIEW_HEIGHT: f32 = 84.;

/// The code of the preview: small, in the code font.
const PREVIEW_CODE_SIZE: f32 = 9.;

const PREVIEW_LINE_HEIGHT: f32 = 12.;

const STYLE_PREVIEW_HEIGHT: f32 = 120.;

/// A few icons of a set (files, then a folder), drawn as the set draws them, without putting it in
/// use.
pub(crate) fn sample_icons(name: &str, ui: &UiColors) -> Vec<FileIcon> {
    icon_themes::sample_icons(Some(name), ui)
}

/// The code a theme card shows, line by line: (highlight scope, text); no scope — plain text.
const SAMPLE_CODE: &[&[(Option<&str>, &str)]] = &[
    &[
        (Some("keyword"), "fn "),
        (Some("function"), "greet"),
        (Some("punctuation.bracket"), "("),
        (Some("variable.parameter"), "n"),
        (None, ": "),
        (Some("type"), "&str"),
        (Some("punctuation.bracket"), ") {"),
    ],
    &[
        (None, "  "),
        (Some("keyword"), "let "),
        (None, "msg = "),
        (Some("string"), "\"Hi\""),
        (None, ";"),
    ],
    &[(None, "  "), (Some("comment"), "// say hello")],
    &[
        (None, "  "),
        (Some("function"), "print"),
        (None, "(msg, "),
        (Some("number"), "42"),
        (None, ");"),
    ],
    &[(Some("punctuation.bracket"), "}")],
];

/// A line of code by its pieces, each in the color `theme` has for its scope.
pub(crate) fn code_pieces(theme: &Theme, line: &[(Option<&str>, &'static str)]) -> Vec<Div> {
    line.iter()
        .map(|(scope, text)| {
            let style = scope.and_then(|scope| theme.style_for(scope));
            div()
                .flex_none()
                .text_color(style.map_or(theme.ui.foreground, |style| style.color))
                .when(style.is_some_and(|style| style.bold), |piece| {
                    piece.font_weight(FontWeight::BOLD)
                })
                .when(style.is_some_and(|style| style.italic), |piece| {
                    piece.italic()
                })
                .child(*text)
        })
        .collect()
}

/// The second line is the current one: its background, as the editor draws the cursor's line.
const SAMPLE_CURRENT_LINE: usize = 1;

/// A color without the glass's transparency: the preview sits on another theme's surface, so it
/// is drawn opaque.
fn opaque(color: Hsla) -> Hsla {
    Hsla { a: 1., ..color }
}

/// A small window in `theme`'s colors: the frame, the tree's island with a few rows (one selected,
/// two with Git colors), and the editor's island with a few lines of code.
pub(crate) fn theme_preview(theme: &Theme) -> Div {
    let ui = theme.ui;
    let bar = |width: f32, color: Hsla| {
        div()
            .h(px(4.))
            .w(gpui::relative(width))
            .rounded(px(2.))
            .bg(UiColors::tint(color, 0.7))
    };
    let tree = div()
        .flex_none()
        .w(px(46.))
        .h_full()
        .p(px(5.))
        .flex()
        .flex_col()
        .gap(px(5.))
        .rounded(px(5.))
        .bg(opaque(ui.island))
        .border_1()
        .border_color(ui.island_border)
        .child(bar(0.7, ui.text_muted))
        .child(
            div()
                .mx(px(-3.))
                .px(px(3.))
                .py(px(2.))
                .rounded(px(3.))
                .bg(ui.list_selected)
                .child(bar(0.8, ui.foreground)),
        )
        .child(bar(0.55, ui.vcs_modified))
        .child(bar(0.75, ui.vcs_added))
        .child(bar(0.5, ui.text_muted));
    let lines = SAMPLE_CODE.iter().enumerate().map(|(index, line)| {
        let pieces = code_pieces(theme, line);
        div()
            .h(px(PREVIEW_LINE_HEIGHT))
            .px(px(4.))
            .flex()
            .items_center()
            .whitespace_nowrap()
            .overflow_hidden()
            .when(index == SAMPLE_CURRENT_LINE, |line| {
                line.bg(ui.current_line)
            })
            .children(pieces)
            // The cursor at the end of the current line, in the theme's cursor color.
            .when(index == SAMPLE_CURRENT_LINE, |line| {
                line.child(
                    div()
                        .flex_none()
                        .ml(px(1.))
                        .w(px(1.5))
                        .h(px(10.))
                        .bg(ui.cursor),
                )
            })
    });
    let editor = div()
        .flex_1()
        .min_w_0()
        .h_full()
        .py(px(5.))
        .flex()
        .flex_col()
        .overflow_hidden()
        .rounded(px(5.))
        .bg(opaque(ui.island))
        .border_1()
        .border_color(ui.island_border)
        .font_family(theme::code_font())
        .text_size(px(PREVIEW_CODE_SIZE))
        .line_height(px(PREVIEW_LINE_HEIGHT))
        .children(lines);
    div()
        .h(px(PREVIEW_HEIGHT))
        .p(px(5.))
        .flex()
        .gap(px(4.))
        .rounded(px(ui::RADIUS_MD))
        .bg(opaque(ui.frame))
        .overflow_hidden()
        .child(tree)
        .child(editor)
}

/// The window drawn small in `theme`'s colors, laid out the way `style` lays it out (part 10.4):
/// Islands — rounded islands apart on the frame with its glow; Flat — panels edge to edge, divided
/// by lines. The title bar with the traffic lights, the launchpad, the tree, the editor with a tab
/// and a few lines of code, the terminal under it, the status bar.
pub(crate) fn style_preview(theme: &Theme, style: UiStyle) -> Div {
    let flat = style == UiStyle::Flat;
    let ui = theme.ui;
    // The preview sits on another surface, so it is drawn opaque, as a Flat window is.
    let surfaces = theme::with_surfaces_for(UiStyle::Flat, theme.clone()).ui;
    let line = ui.island_border;
    let gap = if flat { 0. } else { 3. };
    let bar = |width: f32, color: Hsla| {
        div()
            .flex_none()
            .h(px(3.))
            .w(gpui::relative(width))
            .rounded(px(1.5))
            .bg(UiColors::tint(color, 0.7))
    };
    let code = |scope: &str, width: f32| {
        bar(
            width,
            theme
                .style_for(scope)
                .map_or(ui.foreground, |style| style.color),
        )
    };
    // An island with its border and corners, or a Flat panel (its lines come from the layout).
    let panel = || {
        div()
            .bg(surfaces.island)
            .overflow_hidden()
            .when(!flat, |panel| {
                panel.rounded(px(4.)).border_1().border_color(line)
            })
    };
    let light = |color: Hsla| {
        div()
            .size(px(5.))
            .rounded(px(2.5))
            .bg(UiColors::tint(color, 0.85))
    };
    let title = div()
        .flex_none()
        .h(px(15.))
        .px(px(6.))
        .flex()
        .items_center()
        .gap(px(3.))
        .child(light(ui.red))
        .child(light(ui.amber))
        .child(light(ui.green));
    let tool = |active: bool| {
        div().size(px(6.)).rounded(px(1.5)).bg(if active {
            ui.accent
        } else {
            UiColors::tint(ui.text_muted, 0.45)
        })
    };
    let launchpad = div()
        .flex_none()
        .w(px(13.))
        .h_full()
        .pt(px(if flat { 3. } else { 1. }))
        .flex()
        .flex_col()
        .items_center()
        .gap(px(4.))
        .when(flat, |strip| strip.border_r_1().border_color(line))
        .child(tool(true))
        .child(tool(false))
        .child(tool(false));
    let tree = panel()
        .flex_none()
        .w(px(52.))
        .h_full()
        .p(px(5.))
        .flex()
        .flex_col()
        .gap(px(5.))
        .when(flat, |tree| tree.border_r_1().border_color(line))
        .child(bar(0.7, ui.text_muted))
        .child(
            div()
                .mx(px(-3.))
                .px(px(3.))
                .py(px(2.))
                .rounded(px(2.))
                .bg(ui.list_selected)
                .child(bar(0.8, ui.foreground)),
        )
        .child(bar(0.55, ui.vcs_modified))
        .child(bar(0.75, ui.vcs_added))
        .child(bar(0.5, ui.text_muted));
    let line_of = |indent: f32, pieces: Vec<Div>| {
        div()
            .flex_none()
            .pl(px(indent))
            .flex()
            .gap(px(3.))
            .children(pieces)
    };
    let editor = panel()
        .flex_1()
        .min_h_0()
        .flex()
        .flex_col()
        .child(
            div()
                .flex_none()
                .h(px(11.))
                .px(px(4.))
                .flex()
                .items_center()
                .child(
                    div()
                        .w(px(24.))
                        .h(px(6.))
                        .rounded(px(if flat { 1. } else { 3. }))
                        .bg(ui.list_selected_inactive),
                ),
        )
        .child(
            div()
                .flex_none()
                .h(px(1.))
                .mx(px(if flat { 0. } else { 3. }))
                .bg(ui.divider),
        )
        .child(
            div()
                .flex_1()
                .p(px(5.))
                .flex()
                .flex_col()
                .gap(px(4.))
                .child(line_of(
                    0.,
                    vec![code("keyword", 0.16), code("function", 0.28)],
                ))
                .child(line_of(
                    8.,
                    vec![code("keyword", 0.14), code("string", 0.3)],
                ))
                .child(line_of(8., vec![code("comment", 0.4)]))
                .child(line_of(0., vec![code("punctuation.bracket", 0.05)])),
        );
    let terminal = panel()
        .flex_none()
        .h(px(24.))
        .p(px(5.))
        .flex()
        .flex_col()
        .gap(px(4.))
        .when(flat, |terminal| terminal.border_t_1().border_color(line))
        .child(bar(0.45, ui.text_muted))
        .child(bar(0.25, ui.success));
    let main = div()
        .flex_1()
        .min_w_0()
        .h_full()
        .flex()
        .flex_col()
        .gap(px(gap))
        .child(editor)
        .child(terminal);
    let body = div()
        .flex_1()
        .min_h_0()
        .flex()
        .flex_row()
        .gap(px(gap))
        .pl(px(if flat { 0. } else { 1. }))
        .pr(px(gap))
        .when(flat, |body| body.border_y_1().border_color(line))
        .child(launchpad)
        .child(tree)
        .child(main);
    div()
        .relative()
        .h(px(STYLE_PREVIEW_HEIGHT))
        .flex()
        .flex_col()
        .rounded(px(ui::RADIUS_MD))
        .bg(surfaces.frame)
        // The frame's glow, with the preview's own corners (a child's background isn't clipped by
        // the parent's rounding).
        .when(!flat, |window| {
            window.child(div().absolute().inset_0().rounded(px(ui::RADIUS_MD)).bg(
                gpui::linear_gradient(
                    135.,
                    gpui::linear_color_stop(ui.frame_glow, 0.),
                    gpui::linear_color_stop(UiColors::tint(ui.frame_glow, 0.), 0.55),
                ),
            ))
        })
        .child(title)
        .child(body)
        .child(div().flex_none().h(px(9.)))
}
