use std::time::Duration;

use gpui::prelude::*;
use gpui::{
    AnyElement, App, Div, FontWeight, Hsla, IntoElement, SharedString, div, linear_color_stop,
    linear_gradient, px,
};

use crate::base::components as ui;
use crate::base::icons::{self, IconName, icon};
use crate::base::theme::{self, Theme, UiColors};
use crate::i18n::{tr, trf, trn};
use crate::welcome::ui::scenes::{self, CodeLine, SCENE_CODE, SCENE_TEXT, opaque, phase};
use crate::welcome::ui::scenes_vcs::{
    COLOR_RS, COLOR_RS_BEFORE, TABS_HEIGHT, editor_island, flat, gap,
};

/// The chat's island, open.
const CHAT_WIDTH: f32 = 292.;

// --- Claude Code ---

/// Claude Code: before — the editor alone; the show — ⌘Esc opens the chat beside it: the message,
/// Claude reads the file, its edit lands in the editor too (marked as changed), and the turn ends
/// with "Done" — review and rollback.
pub fn claude(progress: f32, cx: &App) -> AnyElement {
    let open = phase(progress, 0., 0.24);
    let asked = phase(progress, 0.18, 0.36);
    let read = phase(progress, 0.38, 0.52);
    let edited = phase(progress, 0.54, 0.74);
    let done = phase(progress, 0.76, 0.94);
    let ui = Theme::ui(cx);
    let gap = gap(cx);
    let after = edited > 0.5;
    let (code, marks): (&[CodeLine], Vec<(usize, Hsla)>) = if after {
        (
            COLOR_RS,
            vec![
                (1, ui.diff_modified),
                (4, ui.diff_modified),
                (5, ui.diff_added),
                (6, ui.diff_added),
                (7, ui.diff_added),
                (8, ui.diff_added),
            ],
        )
    } else {
        (COLOR_RS_BEFORE, Vec::new())
    };
    let editor = editor_island(code, &marks, edited, Some(4), after, cx)
        .flex_1()
        .min_w_0();
    let chat = (open > 0.01).then(|| {
        chat_island(asked, read, edited, done, cx)
            .w(px(CHAT_WIDTH * open))
            .ml(px(gap * open))
            .opacity(open)
    });
    let content = div().flex_1().min_w_0().flex().child(editor).children(chat);
    scenes::mini_window("palette", "main", None, content, cx).into_any_element()
}

/// The chat: the session's tab, the turn as far as the show is (`asked`, `read`, `edited`, `done`),
/// the field for the next message.
fn chat_island(asked: f32, read: f32, edited: f32, done: f32, cx: &App) -> Div {
    let ui = Theme::ui(cx);
    let working = done < 0.5;
    let status =
        div()
            .size(px(6.))
            .rounded(px(3.))
            .bg(if working { ui.accent } else { ui.success });
    let tabs = div()
        .h(px(TABS_HEIGHT))
        .flex_none()
        .flex()
        .items_center()
        .gap(px(6.))
        .px(px(6.))
        .border_b_1()
        .border_color(ui.divider)
        .child(
            div()
                .h(px(20.))
                .px(px(8.))
                .flex()
                .items_center()
                .gap(px(6.))
                .rounded(px(5.))
                .bg(ui.pressed)
                .border_1()
                .border_color(ui.island_border)
                .whitespace_nowrap()
                .child(tr("Short #rgb in from_hex"))
                .child(status),
        )
        .child(div().flex_1())
        .child(icon(IconName::History, ui.text_muted).size(px(12.)));
    // A step of the turn comes in from a little below as it fades in.
    let step = |amount: f32, element: Div| {
        (amount > 0.01).then(|| element.opacity(amount).mt(px(6. * (1. - amount))))
    };
    let bubble = div().flex().justify_end().child(
        div()
            .max_w(px(210.))
            .px(px(10.))
            .pt(px(6.))
            .pb(px(7.))
            .rounded(px(12.))
            .rounded_br(px(4.))
            .bg(UiColors::tint(ui.accent, 0.17))
            .border_1()
            .border_color(UiColors::tint(ui.accent, 0.26))
            .child(tr("Make from_hex accept the short #rgb form too")),
    );
    let read_row = div()
        .flex()
        .items_center()
        .gap(px(7.))
        .whitespace_nowrap()
        .child(avatar(ui))
        .child(div().text_color(ui.text_muted).child("Read"))
        .child(
            div()
                .font_family(theme::code_font())
                .text_size(px(SCENE_TEXT - 0.5))
                .child("src/color.rs"),
        )
        .child(div().flex_1())
        .child(
            div()
                .text_size(px(SCENE_TEXT - 1.))
                .text_color(ui.dim)
                .child(trn(90, "{n} line", "{n} lines")),
        );
    let edit = div()
        .ml(px(AVATAR + 7.))
        .flex()
        .flex_col()
        .rounded(px(8.))
        .overflow_hidden()
        .border_1()
        .border_color(UiColors::tint(ui.foreground, 0.09))
        .bg(UiColors::tint(ui.foreground, 0.03))
        .child(
            div()
                .h(px(24.))
                .px(px(8.))
                .flex()
                .items_center()
                .gap(px(6.))
                .border_b_1()
                .border_color(ui.divider)
                .child(icon(IconName::Pencil, ui.text_muted).size(px(11.)))
                .child(
                    div()
                        .font_family(theme::code_font())
                        .text_size(px(SCENE_TEXT - 0.5))
                        .child("src/color.rs"),
                )
                .child(div().text_color(ui.diff_added).child("+3"))
                .child(div().text_color(ui.error).child("−1")),
        )
        .child(
            div()
                .py(px(3.))
                .font_family(theme::code_font())
                .text_size(px(SCENE_CODE - 1.5))
                .line_height(px(15.))
                .whitespace_nowrap()
                .overflow_hidden()
                .child(diff_line(
                    false,
                    &[
                        (Some("keyword"), "let "),
                        (None, "(r, g, b) = "),
                        (Some("function"), "parse_long"),
                        (None, "(d)?;"),
                    ],
                    cx,
                ))
                .child(diff_line(
                    true,
                    &[
                        (Some("keyword"), "let "),
                        (None, "(r, g, b) = "),
                        (Some("keyword"), "match "),
                        (None, "d."),
                        (Some("function"), "len"),
                        (None, "() {"),
                    ],
                    cx,
                ))
                .child(diff_line(
                    true,
                    &[
                        (None, "    "),
                        (Some("number"), "3"),
                        (None, " => "),
                        (Some("function"), "parse_short"),
                        (None, "(d)?,"),
                    ],
                    cx,
                )),
        );
    // "Done", as the turn's last card: the time, Review and Rollback, the files it changed.
    let duration = crate::agents::transcript::format_duration(Duration::from_secs(5));
    let done_card = div()
        .ml(px(AVATAR + 7.))
        .pb(px(5.))
        .flex()
        .flex_col()
        .rounded(px(8.))
        .border_1()
        .border_color(UiColors::tint(ui.foreground, 0.09))
        .bg(UiColors::tint(ui.foreground, 0.03))
        .whitespace_nowrap()
        .child(
            div()
                .h(px(28.))
                .px(px(9.))
                .flex()
                .items_center()
                .gap(px(6.))
                .child(icon(IconName::CheckCircle, ui.success).size(px(13.)))
                .child(
                    div()
                        .font_weight(FontWeight::MEDIUM)
                        .child(trf("Done in {0}", &[&duration])),
                )
                .child(div().flex_1())
                .child(div().text_color(ui.accent_text).child(tr("Review")))
                .child(div().text_color(ui.accent_text).child(tr("Rollback"))),
        )
        .child(
            div()
                .px(px(10.))
                .pt(px(2.))
                .pb(px(2.))
                .child(ui::section_label(tr("Changed Files"), ui)),
        )
        .child(
            div()
                .h(px(20.))
                .px(px(10.))
                .flex()
                .items_center()
                .gap(px(6.))
                .child(icons::file_icon("color.rs", &ui).render().size(px(11.)))
                .child(
                    div()
                        .font_family(theme::code_font())
                        .text_size(px(SCENE_TEXT - 0.5))
                        .child("src/color.rs"),
                )
                .child(div().text_color(ui.diff_added).child("+3"))
                .child(div().text_color(ui.error).child("−1")),
        );
    let feed = div()
        .flex_1()
        .min_h_0()
        .overflow_hidden()
        .p(px(10.))
        .flex()
        .flex_col()
        .gap(px(9.))
        .line_height(px(16.))
        .children(step(asked, bubble))
        .children(step(read, read_row))
        .children(step(edited, edit))
        .children(step(done, done_card));
    let composer = div()
        .mx(px(8.))
        .mb(px(8.))
        .h(px(32.))
        .flex_none()
        .px(px(10.))
        .flex()
        .items_center()
        .rounded(px(9.))
        .bg(opaque(ui.input_background))
        .border_1()
        .border_color(ui.input_border)
        .text_color(ui.dim)
        .whitespace_nowrap()
        .overflow_hidden()
        .child(tr("Ask Claude… @ for files, / for commands"));
    let content = div()
        .w(px(CHAT_WIDTH))
        .h_full()
        .flex()
        .flex_col()
        .child(tabs)
        .child(feed)
        .child(composer);
    scenes::island(cx)
        .flex_none()
        .h_full()
        .when(flat(cx), |island| {
            island.border_l_1().border_color(ui.island_border)
        })
        .child(content)
}

/// Claude's avatar in the small chat: its orange circle with the mark.
const AVATAR: f32 = 20.;

fn avatar(ui: UiColors) -> Div {
    let deeper = Hsla {
        l: (ui.claude.l - 0.08).max(0.),
        ..ui.claude
    };
    div()
        .size(px(AVATAR))
        .flex_none()
        .rounded(px(AVATAR / 2.))
        .flex()
        .items_center()
        .justify_center()
        .bg(linear_gradient(
            135.,
            linear_color_stop(ui.claude, 0.),
            linear_color_stop(deeper, 1.),
        ))
        .child(icon(IconName::Claude, ui.on_accent).size(px(11.)))
}

/// A line of the edit card's diff: added (`+`, the added background) or removed (`-`), its code in
/// the theme's colors.
fn diff_line(added: bool, pieces: CodeLine, cx: &App) -> Div {
    let theme = Theme::get(cx);
    let ui = theme.ui;
    let sign: SharedString = if added { "+ ".into() } else { "- ".into() };
    div()
        .px(px(8.))
        .flex()
        .bg(if added {
            ui.diff_added_bg
        } else {
            ui.diff_deleted_bg
        })
        .child(
            div()
                .flex_none()
                .text_color(if added { ui.diff_added } else { ui.error })
                .child(sign),
        )
        .children(pieces.iter().map(|(scope, text)| {
            let style = scope.and_then(|scope| theme.style_for(scope));
            div()
                .flex_none()
                .text_color(style.map_or(ui.foreground, |style| style.color))
                .child(text.to_string())
        }))
}
