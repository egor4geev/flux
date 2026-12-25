use gpui::prelude::*;
use gpui::{AnyElement, App, Div, FontWeight, SharedString, div, px, relative};

use crate::base::components as ui;
use crate::base::icons::IconName;
use crate::base::motion::Appear;
use crate::base::theme::{Theme, UiColors};
use crate::frame::appearance_settings::code_pieces;
use crate::i18n::{tr, trn};
use crate::welcome::ui::guide::Tour;
use crate::welcome::ui::pictures::implementations::parts::{
    agent, code, code_font, code_line, file, pane, row, side, sign, solid, window,
};

const HEIGHT: f32 = 372.;

const TEXT: f32 = 11.;

const CODE: f32 = 10.5;

const SMALL: f32 = 10.;

/// What the search of the picture has typed.
const TYPED: &str = "pal";

const TOOLS: [IconName; 5] = [
    IconName::Agents,
    IconName::Project,
    IconName::FindInFiles,
    IconName::Commit,
    IconName::Flows,
];

/// The window a slide of the tour shows; `tried` — how many times its keys were pressed: what they
/// bring comes into view each time.
pub fn tour_window(tour: Tour, tried: usize, cx: &App) -> Div {
    let ui = Theme::ui(cx);
    let comes = |part: Div| comes(tour, tried, part);
    let open = match tour {
        Tour::Agents => 0,
        Tour::Git => 3,
        Tour::Search | Tour::Code | Tour::Windows => 1,
    };
    let window = window(&TOOLS, open, 13., ui)
        .h(px(HEIGHT))
        .text_size(px(TEXT));
    match tour {
        Tour::Search => {
            window
                .child(tree(ui))
                .child(editor(10, cx))
                .child(over(0.16, 54., comes(search(ui))))
        }
        Tour::Code => window
            .child(broken_file(cx))
            .child(over(0.28, 158., comes(fixes(ui)))),
        Tour::Git => window.child(changes(ui)).child(log(comes, ui)),
        Tour::Agents => window.child(sessions(ui)).child(turn(comes, ui)),
        Tour::Windows => window
            .child(
                div()
                    .flex_none()
                    .w(relative(0.35))
                    .h_full()
                    .child(comes(div().size_full().child(tree(ui).w_full()))),
            )
            .child(editor(5, cx).child(terminal(ui))),
    }
}

/// Before the keys are pressed the part is simply there.
fn comes(tour: Tour, tried: usize, part: Div) -> AnyElement {
    if tried == 0 {
        return part.into_any_element();
    }
    let id = SharedString::from(format!("tour-{tour:?}-{tried}"));
    Appear::slide(0., -7.).apply(id, part)
}

/// A place over the window, `left` of its width from the side and `top` pixels down.
fn over(left: f32, top: f32, part: AnyElement) -> Div {
    div()
        .absolute()
        .left(relative(left))
        .right(relative(0.1))
        .top(px(top))
        .child(part)
}

/// A menu or a small window over the others.
fn popup(ui: UiColors) -> Div {
    div()
        .w_full()
        .p(px(5.))
        .flex()
        .flex_col()
        .rounded(px(9.))
        .border_1()
        .border_color(ui.elevated_border)
        .bg(solid(ui.elevated))
        // The near half of a popup's shadow: the far one would cover this whole picture.
        .shadow(ui::popover_shadow(ui).into_iter().take(1).collect())
}

fn note(text: impl Into<SharedString>, ui: UiColors) -> Div {
    div()
        .flex_none()
        .text_size(px(SMALL))
        .text_color(ui.text_muted)
        .child(text.into())
}

fn tree(ui: UiColors) -> Div {
    side(tr("Project"), ui)
        .child(row(sign(IconName::Folder, ui.text_soft), "src", false, ui))
        .child(row(file("palette.rs", ui), "palette.rs", true, ui).pl(px(16.)))
        .child(row(file("theme.rs", ui), "theme.rs", false, ui).pl(px(16.)))
        .child(row(file("Cargo.toml", ui), "Cargo.toml", false, ui))
}

fn editor(lines: usize, cx: &App) -> Div {
    let ui = Theme::ui(cx);
    pane(ui)
        .gap(px(5.))
        .child(row(file("palette.rs", ui), "palette.rs", false, ui))
        .child(code(lines, CODE, cx))
}

fn search(ui: UiColors) -> Div {
    let caret = div().w(px(1.)).h(px(13.)).bg(ui.accent);
    let typed = div()
        .mb(px(4.))
        .px(px(6.))
        .min_h(px(27.))
        .flex()
        .items_center()
        .border_b_1()
        .border_color(ui.divider)
        .child(sign(IconName::Search, ui.text_soft))
        .child(div().ml(px(6.)).child(TYPED))
        .child(caret);
    let found = |name: &'static str, place: &'static str, chosen: bool| {
        let mark = div()
            .rounded(px(3.))
            .bg(UiColors::tint(ui.accent, 0.24))
            .child(TYPED);
        div()
            .min_h(px(22.))
            .px(px(6.))
            .flex()
            .items_center()
            .rounded(px(ui::RADIUS_XS))
            .when(chosen, |row| row.bg(ui.accent_soft))
            .child(div().mr(px(6.)).child(file(name, ui)))
            .child(mark)
            .child(div().flex_1().child(&name[TYPED.len()..]))
            .child(note(place, ui))
    };
    popup(ui)
        .child(typed)
        .child(found("palette.rs", "src/colors", true))
        .child(found("palette_test.rs", "tests", false))
        .child(found("palette.json", "assets", false))
}

/// The file with a mistake in the name of a field.
fn broken_file(cx: &App) -> Div {
    let theme = Theme::get(cx);
    let ui = theme.ui;
    let errors = trn(1, "{n} error", "{n} errors");
    let rest: &[(Option<&str>, &'static str)] = &[
        (None, ": "),
        (Some("type"), "Color"),
        (None, "::"),
        (Some("function"), "hex"),
        (None, "("),
        (Some("string"), "\"#89B4E2\""),
        (None, "),"),
    ];
    let wrong = div()
        .flex_none()
        .underline()
        .text_decoration_wavy()
        .text_decoration_1()
        .text_decoration_color(ui.error)
        .text_color(ui.foreground)
        .child("accnt");
    let mut line = vec![div().flex_none().child("    "), wrong];
    line.extend(code_pieces(theme, rest));
    pane(ui)
        .gap(px(5.))
        .child(
            row(file("palette.rs", ui), "palette.rs", false, ui)
                .child(note(errors, ui).text_color(ui.error)),
        )
        .child(code(4, CODE, cx).child(code_line(line, CODE)))
}

fn fixes(ui: UiColors) -> Div {
    popup(ui)
        .child(row(
            sign(IconName::Bulb, ui.warning),
            tr("Change to accent"),
            true,
            ui,
        ))
        .child(row(
            sign(IconName::Agents, ui.text_soft),
            tr("Fix with Agent"),
            false,
            ui,
        ))
        .child(row(
            sign(IconName::Pencil, ui.text_soft),
            tr("Extract into a variable"),
            false,
            ui,
        ))
}

fn changes(ui: UiColors) -> Div {
    let changed = |name: &'static str, lines: &'static str, chosen: bool| {
        row(sign(IconName::Check, ui.accent_text), name, chosen, ui)
            .child(note(lines, ui).text_color(ui.success))
    };
    let message = div()
        .mt(px(14.))
        .mb(px(7.))
        .mx(px(2.))
        .px(px(8.))
        .py(px(7.))
        .rounded(px(6.))
        .border_1()
        .border_color(ui.island_border)
        .bg(solid(ui.editor))
        .whitespace_normal()
        .child(tr("Palette: shades"));
    let commit = div()
        .mx(px(2.))
        .py(px(5.))
        .rounded(px(6.))
        .bg(ui.accent)
        .text_color(ui.on_accent)
        .text_center()
        .font_weight(FontWeight::MEDIUM)
        .child(tr("Commit"));
    side(tr("Changes"), ui)
        .child(changed("palette.rs", "+18", true))
        .child(changed("theme.rs", "+4", false))
        .child(message)
        .child(commit)
}

/// The log: the commit just made is at its top.
fn log(comes: impl Fn(Div) -> AnyElement, ui: UiColors) -> Div {
    let commit = |text: &'static str, last: bool| {
        let line = (!last).then(|| {
            div()
                .absolute()
                .left(px(3.))
                .top(px(7.))
                .w(px(1.))
                .h(px(20.))
                .bg(UiColors::tint(ui.accent, 0.5))
        });
        let point = div()
            .relative()
            .flex_none()
            .size(px(7.))
            .rounded(px(4.))
            .bg(ui.accent)
            .children(line);
        div()
            .min_h(px(27.))
            .px(px(6.))
            .flex()
            .items_center()
            .gap(px(6.))
            .child(point)
            .child(div().flex_1().min_w_0().truncate().child(text))
    };
    let branch = ui::tag("main", ui).h(px(16.)).text_size(px(SMALL));
    pane(ui)
        .child(comes(commit(tr("Palette: shades"), false).child(branch)))
        .child(commit(tr("Tests of from_hex"), false))
        .child(commit(tr("Theme: warm colors"), false))
        .child(commit(tr("First commit"), true))
}

fn sessions(ui: UiColors) -> Div {
    side(tr("Agents"), ui)
        .child(row(agent(IconName::Claude, ui), tr("Short #rgb"), true, ui))
        .child(row(agent(IconName::ChatGpt, ui), tr("Contrast"), false, ui).pl(px(16.)))
        .child(row(agent(IconName::Gemini, ui), tr("Tests"), false, ui))
}

/// A turn of an agent: what was asked, the edit, and what the turn changed.
fn turn(comes: impl Fn(Div) -> AnyElement, ui: UiColors) -> Div {
    let asked = div()
        .flex_none()
        .max_w(relative(0.88))
        .px(px(9.))
        .py(px(6.))
        .rounded(px(ui::RADIUS_SM))
        .bg(ui.hover)
        .text_color(ui.foreground)
        .whitespace_normal()
        .child(tr("Let from_hex understand #rgb"));
    let framed = || {
        div()
            .rounded(px(ui::RADIUS_SM))
            .border_1()
            .border_color(ui.island_border)
    };
    let line = |text: &'static str, color| {
        code_font(CODE)
            .text_color(color)
            .child(code_line(vec![div().child(text)], CODE))
    };
    let edit = framed()
        .mt(px(4.))
        .p(px(5.))
        .child(
            row(file("color.rs", ui), "color.rs", false, ui)
                .child(note("+6", ui).text_color(ui.success))
                .child(note("−1", ui).text_color(ui.error)),
        )
        .child(line("−  if s.len() != 7 {", ui.error))
        .child(line("+  if s.len() == 4 {", ui.success));
    let summary = framed().py(px(3.)).child(
        row(
            sign(IconName::CheckCircle, ui.success),
            trn(1, "{n} file changed", "{n} files changed"),
            false,
            ui,
        )
        .text_color(ui.foreground)
        .child(note(tr("Review"), ui)),
    );
    pane(ui)
        .gap(px(5.))
        .child(div().flex_none().flex().justify_end().child(asked))
        .child(edit)
        .child(comes(summary))
}

fn terminal(ui: UiColors) -> Div {
    div()
        .absolute()
        .left_0()
        .right_0()
        .bottom_0()
        .px(px(7.))
        .pt(px(6.))
        .pb(px(9.))
        .rounded_b(px(ui::RADIUS_SM - 1.))
        .border_t_1()
        .border_color(ui.island_border)
        .bg(solid(ui.frame).blend(ui.island))
        .child(row(
            sign(IconName::Terminal, ui.text_soft),
            tr("Terminal"),
            false,
            ui,
        ))
        .child(
            code_font(CODE)
                .child(code_line(vec![div().child("aurora % cargo test")], CODE))
                .child(code_line(vec![div().child("12 passed")], CODE).text_color(ui.success)),
        )
}
