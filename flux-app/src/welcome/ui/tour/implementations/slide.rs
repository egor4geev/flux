use gpui::prelude::*;
use gpui::{AnyElement, ClickEvent, Context, Div, FontWeight, div, px, relative};

use crate::base::components as ui;
use crate::base::icons::{IconName, icon};
use crate::base::theme::{Theme, UiColors};
use crate::i18n::{tr, trf};
use crate::welcome::ui::guide::{Tour, WelcomeGuide, by_tab, heading, key_cap, key_row};
use crate::welcome::ui::pictures::tour_window;
use crate::welcome::ui::tour::{copy, task_action};

/// The share of the slide the picture takes, and the gap between it and the words.
const PICTURE: f32 = 0.532;

const GAP: f32 = 26.;

pub fn render(tour: Tour, guide: &mut WelcomeGuide, cx: &mut Context<WelcomeGuide>) -> AnyElement {
    let ui = Theme::ui(cx);
    let copy = copy(tour);
    let tried = guide.tasks.tried(tour);
    let rows: Vec<Div> = copy
        .keys
        .iter()
        .filter_map(|(action, label)| {
            let keys = ui::shortcut_for(action.as_ref(), cx)?;
            Some(key_row(*label, &keys, ui))
        })
        .collect();
    let words = div()
        .flex_1()
        .min_w_0()
        .child(heading(copy.title, copy.lead, ui))
        .child(div().border_t_1().border_color(ui.divider).children(rows))
        .children(task(tour, copy.done, tried > 0, ui, cx));
    div()
        .w_full()
        .flex()
        .items_start()
        .gap(px(GAP))
        .child(words)
        .child(
            div()
                .flex_none()
                .w(relative(PICTURE))
                .child(tour_window(tour, tried, cx)),
        )
        .into_any_element()
}

/// The live task: "Try it yourself: press ⌘P", and once the keys are pressed, what they do. A click
/// shows it without them. Nothing when the action has no keys.
fn task(
    tour: Tour,
    done_text: &str,
    done: bool,
    ui: UiColors,
    cx: &mut Context<WelcomeGuide>,
) -> Option<impl IntoElement + use<>> {
    let keys = ui::shortcut_for(task_action(tour).as_ref(), cx)?;
    let tip = if done {
        tr("Show it once more")
    } else {
        tr("Show it without the keyboard")
    };
    let card = div()
        .id("welcome-task")
        .mt(px(14.))
        .min_h(px(40.))
        .px(px(11.))
        .py(px(8.))
        .flex()
        .items_center()
        .gap(px(9.))
        .rounded(px(ui::RADIUS_MD))
        .border_1()
        .line_height(px(19.))
        .cursor_pointer()
        .hover(move |style| style.bg(ui.accent_soft))
        .tooltip(ui::tooltip(tip, None))
        .on_click(cx.listener(move |guide, _: &ClickEvent, _, cx| {
            guide.tasks.try_task(tour);
            cx.notify();
        }));
    let card = if done {
        let words = div()
            .flex_1()
            .min_w_0()
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(tr("You got it.")),
            )
            .child(
                div()
                    .text_color(ui.text_soft)
                    .child(trf(done_text, &[&keys])),
            );
        card.border_color(UiColors::tint(ui.success, 0.4))
            .child(icon(IconName::CheckCircle, ui.success).size(px(17.)))
            .child(words)
    } else {
        card.border_dashed()
            .border_color(UiColors::tint(ui.accent, 0.55))
            .child(tr("Try it yourself: press"))
            .child(key_cap(&keys, ui))
    };
    Some(by_tab(card, ui))
}
