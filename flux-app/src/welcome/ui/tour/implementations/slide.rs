use gpui::prelude::*;
use gpui::{AnyElement, App, BoxShadow, Context, Div, FontWeight, Window, div, point, px};

use crate::base::components as ui;
use crate::base::icons::{IconName, icon};
use crate::base::theme::{Theme, UiColors};
use crate::i18n::{tr, trf};
use crate::welcome::ui::guide::{Tour, WelcomeGuide, heading};
use crate::welcome::ui::scenes;
use crate::welcome::ui::tour::{copy, task_action};

/// The left column: the heading, the keys, the task.
const TEXT_WIDTH: f32 = 330.;

/// The keycaps' column of a key row: the keys end at its right edge, the labels line up after it.
const KEYS_WIDTH: f32 = 86.;

const KEY_ROW_HEIGHT: f32 = 36.;

pub fn render(
    tour: Tour,
    guide: &mut WelcomeGuide,
    _window: &mut Window,
    cx: &mut Context<WelcomeGuide>,
) -> AnyElement {
    let ui = Theme::ui(cx);
    let copy = copy(tour, cx);
    let number = Tour::ALL.iter().position(|t| *t == tour).unwrap_or(0) + 1;
    let eyebrow = trf("Tour · {0} of {1}", &[&number, &Tour::ALL.len()]);
    let rows = copy.keys.iter().filter_map(|(action, label)| {
        let keys = ui::shortcut_for(action.as_ref(), cx)?;
        Some(key_row(&keys, label, ui))
    });
    let done = guide.tasks.done.contains_key(&tour);
    let text = div()
        .w(px(TEXT_WIDTH))
        .flex_none()
        .flex()
        .flex_col()
        .child(heading(eyebrow, copy.title, copy.lead, ui))
        .child(
            div()
                .mt(px(22.))
                .ml(px(-14.))
                .flex()
                .flex_col()
                .children(rows),
        )
        .children(task(tour, copy.done, done, ui, cx));
    let picture = div()
        .flex_1()
        .min_w_0()
        .pt(px(12.))
        .flex()
        .justify_center()
        .child(scenes::scene(tour, guide.tasks.progress(tour), cx));
    div()
        .size_full()
        .relative()
        .child(glow(ui))
        .child(
            div()
                .size_full()
                .pt(px(34.))
                .pl(px(36.))
                .pr(px(20.))
                .flex()
                .items_start()
                .gap(px(14.))
                .child(text)
                .child(picture),
        )
        .into_any_element()
}

/// A soft light of the accent behind the picture: the shadow of an empty circle, blurred wide (gpui
/// has no radial gradients).
fn glow(ui: UiColors) -> Div {
    const SIZE: f32 = 320.;
    div()
        .absolute()
        .top(px(256. - SIZE / 2.))
        .right(px(300. - SIZE / 2.))
        .size(px(SIZE))
        .rounded(px(SIZE / 2.))
        .shadow(vec![BoxShadow {
            color: UiColors::tint(ui.accent, 0.26),
            offset: point(px(0.), px(0.)),
            blur_radius: px(170.),
            spread_radius: px(50.),
        }])
}

/// A key row: the keycaps at the right edge of their column, what they do after them.
fn key_row(keys: &str, label: &str, ui: UiColors) -> Div {
    div()
        .h(px(KEY_ROW_HEIGHT))
        .flex()
        .items_center()
        .gap_3()
        .child(
            div()
                .w(px(KEYS_WIDTH))
                .flex_none()
                .flex()
                .justify_end()
                .child(ui::keys(keys, ui)),
        )
        .child(div().text_size(px(13.5)).child(label.to_string()))
}

/// The live task: "Try it yourself: press ⌘P", and once the keys are pressed, what they did.
/// Nothing when the action has no keys.
fn task(tour: Tour, done_text: &str, done: bool, ui: UiColors, cx: &App) -> Option<Div> {
    let keys = ui::shortcut_for(task_action(tour).as_ref(), cx)?;
    let card = div()
        .mt(px(18.))
        .px(px(12.))
        .py(px(10.))
        .flex()
        .gap(px(10.))
        .rounded(px(10.))
        .border_1()
        .text_size(px(12.5))
        .line_height(px(18.));
    Some(if done {
        card.bg(UiColors::tint(ui.success, 0.12))
            .border_color(UiColors::tint(ui.success, 0.35))
            .child(
                icon(IconName::CheckCircle, ui.success)
                    .size(px(16.))
                    .mt(px(1.)),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(tr("You got it.")),
                    )
                    .child(
                        div()
                            .text_color(ui.text_muted)
                            .child(trf(done_text, &[&keys])),
                    ),
            )
    } else {
        card.items_center()
            .bg(ui.accent_soft)
            .border_color(UiColors::tint(ui.accent, 0.45))
            .child(icon(IconName::Sparkle, ui.accent_text).size(px(15.)))
            .child(tr("Try it yourself: press"))
            .child(ui::keys(&keys, ui))
    })
}
