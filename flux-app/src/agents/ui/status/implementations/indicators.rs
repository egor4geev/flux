use std::time::{Duration, Instant};

use gpui::prelude::*;
use gpui::{
    Animation, AnimationExt, AnyElement, AnyView, App, Div, ElementId, Entity, FontWeight, Window,
    div, px,
};

use crate::agents::model::status::{Glance, GlanceState, compact_elapsed};
use crate::agents::session::ClaudeSession;
use crate::agents::ui::status::StatusTooltip;
use crate::base::icons::{IconName, icon};
use crate::base::motion::TransitionExt;
use crate::base::theme::{self, UiColors};

/// The dot of a session's status and its badges: a pulsing dot while it works (with what runs —
/// a command and its clock, subagents, background tasks), amber while it waits for the user, the
/// success color when it finished out of sight, a hollow ring when ready.
pub fn glyph(glance: &Glance, unseen: bool, id: impl Into<ElementId>, ui: UiColors) -> Div {
    let dot = dot(glance, unseen, id, ui);
    let working = glance.state == GlanceState::Working;
    let clock = glance.since.map(|since| compact_elapsed(since.elapsed()));
    let command = glance.command.as_ref().filter(|_| working).map(|_| {
        badge(
            IconName::Terminal,
            clock.clone().unwrap_or_default(),
            true,
            ui,
        )
    });
    let agents = (!glance.agents.is_empty())
        .then(|| badge(IconName::Agent, glance.agents.len().to_string(), false, ui));
    let background = (glance.background > 0)
        .then(|| badge(IconName::Clock, glance.background.to_string(), false, ui));
    div()
        .flex_none()
        .flex()
        .items_center()
        .gap_1()
        .child(
            div()
                .flex_none()
                .size(px(10.))
                .flex()
                .items_center()
                .justify_center()
                .child(dot),
        )
        .children(command)
        .children(agents)
        .children(background)
}

/// The dot alone: pulsing while the session works, amber while it waits, the success color when it
/// finished out of sight, red after an error, a hollow ring when ready (the console's rows). Its
/// color crossfades as the state changes (`FADE`): the same elements in every state keep the fade.
pub fn dot(glance: &Glance, unseen: bool, id: impl Into<ElementId>, ui: UiColors) -> AnyElement {
    let id = id.into();
    // Animations off (the setting, Reduce Motion): a steady dot, no repeating frames.
    let pulsing = matches!(glance.state, GlanceState::Working | GlanceState::Starting)
        && crate::base::motion::enabled();
    let fill = match glance.state {
        GlanceState::Working | GlanceState::Starting => ui.accent,
        GlanceState::Waiting => ui.warning,
        GlanceState::Failed => ui.error,
        GlanceState::Stopped => ui.dim,
        GlanceState::Idle if unseen => ui.success,
        GlanceState::Idle => gpui::transparent_black(),
    };
    // The ready ring: an outline, no fill.
    let ring =
        (glance.state == GlanceState::Idle && !unseen).then(|| UiColors::tint(ui.text_muted, 0.6));
    // The pulse repeats while the session works; otherwise the animation ends at once (it asks
    // for no frames), only keeping the element the same.
    let animation = if pulsing {
        Animation::new(Duration::from_millis(1100)).repeat()
    } else {
        Animation::new(Duration::from_nanos(1))
    };
    div()
        .flex_none()
        .size(px(7.))
        .rounded(px(4.))
        .border_1()
        .with_animation(id.clone(), animation, move |dot, delta| {
            if pulsing {
                dot.opacity(0.35 + 0.65 * (1. - (2. * delta - 1.).abs()))
            } else {
                dot
            }
        })
        .with_transition(
            ElementId::NamedChild(Box::new(id), "fill".into()),
            fill,
            crate::base::motion::FADE,
            move |dot, fill| dot.map_element(|dot| dot.bg(fill).border_color(ring.unwrap_or(fill))),
        )
        .into_any_element()
}

/// A small pill: an icon and a short text (a clock, a count).
fn badge(name: IconName, text: String, accent: bool, ui: UiColors) -> AnyElement {
    let color = if accent {
        ui.accent_text
    } else {
        ui.text_muted
    };
    let fill = if accent {
        UiColors::tint(ui.accent, 0.16)
    } else {
        UiColors::tint(ui.foreground, 0.07)
    };
    div()
        .flex_none()
        .h(px(16.))
        .px(px(5.))
        .flex()
        .items_center()
        .gap(px(3.))
        .rounded(px(8.))
        .bg(fill)
        .text_size(px(theme::TEXT_XS - 0.5))
        .font_weight(FontWeight::MEDIUM)
        .text_color(color)
        .child(icon(name, color).size(px(10.)))
        .child(text)
        .into_any_element()
}

/// The tooltip of a session's status: its title, what runs or waits; `hint` — over the status
/// itself, where a click on it goes. It reads the session as it draws, so the clocks go on.
pub fn tooltip(
    session: Entity<ClaudeSession>,
    finished: Option<Instant>,
    hint: bool,
) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
    move |window, cx| {
        let tooltip = StatusTooltip {
            session: session.clone(),
            finished,
            hint,
            handoff: window.tooltip_handoff(),
        };
        cx.new(|_| tooltip).into()
    }
}
