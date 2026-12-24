use std::time::Duration;

use flux_agent::{EntryId, ToolState};
use gpui::prelude::*;
use gpui::{
    Animation, AnimationExt, AnyElement, Context, Div, FontWeight, Hsla, Stateful, Svg,
    Transformation, div, px, radians,
};

use crate::chat::AgentChat;
use flux_base::components::{self as ui, RADIUS_SM};
use flux_base::i18n::tr;
use flux_base::icons::{self, IconName, icon};
use flux_base::motion::{self, TransitionExt};
use flux_base::theme::{self, UiColors};

/// Claude's avatar, and the room its side of the conversation keeps for it.
pub(in crate::ui::transcript) const AVATAR: f32 = 24.;

// --- Small elements ---

/// The session's agent: its glyph in its own color on a light circle.
pub(in crate::ui::transcript) fn avatar(
    descriptor: &flux_agent::AgentDescriptor,
    ui: UiColors,
) -> AnyElement {
    avatar_circle(icons::agent_brand_icon(descriptor, 15., ui), ui)
}

/// A subagent in its own conversation.
pub(in crate::ui::transcript) fn agent_avatar(ui: UiColors) -> AnyElement {
    avatar_circle(icon(IconName::Agent, ui.accent).size(px(14.)), ui)
}

fn avatar_circle(glyph: impl IntoElement, ui: UiColors) -> AnyElement {
    div()
        .flex_none()
        .size(px(AVATAR))
        .rounded(px(AVATAR / 2.))
        .flex()
        .items_center()
        .justify_center()
        .border_1()
        .border_color(ui.divider)
        .bg(ui.input_background)
        .child(glyph)
        .into_any_element()
}

/// The `!` of a shell command.
pub(in crate::ui::transcript) fn bang_badge(ui: UiColors) -> AnyElement {
    div()
        .flex_none()
        .h(px(20.))
        .px(px(6.))
        .flex()
        .items_center()
        .rounded(px(5.))
        .bg(UiColors::tint(ui.success, 0.16))
        .font_family(theme::code_font())
        .font_weight(FontWeight::BOLD)
        .text_size(px(12.))
        .text_color(ui.success)
        .child("!")
        .into_any_element()
}

/// "+4 −1": added lines in green, removed in red.
pub(crate) fn counts_label(added: usize, removed: usize, ui: UiColors) -> AnyElement {
    div()
        .flex_none()
        .flex()
        .gap(px(4.))
        .text_size(px(theme::TEXT_SM))
        .font_family(theme::code_font())
        .when(added > 0, |row| {
            row.child(div().text_color(ui.diff_added).child(format!("+{added}")))
        })
        .when(removed > 0, |row| {
            row.child(div().text_color(ui.error).child(format!("−{removed}")))
        })
        .into_any_element()
}

/// A small square button with an icon (22 px), for rows and cards.
pub(in crate::ui::transcript) fn small_button(
    id: impl Into<gpui::ElementId>,
    name: IconName,
    ui: UiColors,
) -> Stateful<Div> {
    small_button_frame(id, ui).child(icon(name, ui.text_muted).size(px(13.)))
}

/// [`small_button`] without its icon.
pub(in crate::ui::transcript) fn small_button_frame(
    id: impl Into<gpui::ElementId>,
    ui: UiColors,
) -> Stateful<Div> {
    div()
        .id(id)
        .flex_none()
        .size(px(22.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(ui::RADIUS_XS + 1.))
        .cursor_pointer()
        .hover(move |style| style.bg(ui.hover))
}

/// The copy button of entry `id` was pressed: it shows its check mark for a moment
/// ([`ui::Copied`]).
pub(in crate::ui::transcript) fn note_copied(
    chat: &mut AgentChat,
    id: EntryId,
    cx: &mut Context<AgentChat>,
) {
    let mut copied = ui::Copied::default();
    copied.now(cx);
    chat.shown_transcript_mut().copied = Some((id, copied));
}

/// The icon of a copy button, `size` pixels: the copy icon (`idle`) and, a moment after a click,
/// the check mark (`done`) crossfade ([`motion::FADE`]). The button's id keeps the fade.
pub(in crate::ui::transcript) fn copy_icon(
    copied: bool,
    size: f32,
    idle: Hsla,
    done: Hsla,
) -> AnyElement {
    let shown = if copied { 1. } else { 0. };
    let fade = |icon: Svg, value: f32| icon.opacity(value);
    div()
        .relative()
        .flex_none()
        .size(px(size))
        .child(icon(IconName::Copy, idle).size(px(size)).with_transition(
            "copy-idle",
            1. - shown,
            motion::FADE,
            fade,
        ))
        .child(div().absolute().top_0().left_0().size(px(size)).child(
            icon(IconName::Check, done).size(px(size)).with_transition(
                "copy-done",
                shown,
                motion::FADE,
                fade,
            ),
        ))
        .into_any_element()
}

/// A pulsing dot: something runs. With animations off it shows steady.
pub(in crate::ui::transcript) fn pulse(id: impl Into<gpui::ElementId>, ui: UiColors) -> AnyElement {
    let dot = div().flex_none().size(px(7.)).rounded(px(4.)).bg(ui.accent);
    if !motion::enabled() {
        return dot.into_any_element();
    }
    dot.with_animation(
        id,
        Animation::new(Duration::from_millis(900)).repeat(),
        |dot, delta| dot.opacity(0.3 + 0.7 * (1. - (2. * delta - 1.).abs())),
    )
    .into_any_element()
}

/// A row's chevron: points right, and turns down as the row opens (`POP`). The row's id scopes
/// the turn.
pub(in crate::ui::transcript) fn chevron(expanded: bool, ui: UiColors) -> impl IntoElement {
    icon(IconName::ChevronRight, ui.dim)
        .size(px(12.))
        .with_transition(
            "chevron",
            if expanded { 1. } else { 0. },
            motion::POP,
            |chevron, turn: f32| {
                chevron.with_transformation(Transformation::rotate(radians(
                    turn * std::f32::consts::FRAC_PI_2,
                )))
            },
        )
}

/// The state of a tool call at the row's end; nothing for a call that went well.
pub(in crate::ui::transcript) fn state_mark(state: ToolState, ui: UiColors) -> Option<AnyElement> {
    let (label, color) = match state {
        ToolState::Waiting => (tr("waiting for your answer"), ui.warning),
        ToolState::Failed => (tr("failed"), ui.error),
        ToolState::Denied => (tr("refused"), ui.warning),
        ToolState::Interrupted => (tr("stopped"), ui.dim),
        ToolState::Streaming | ToolState::Running | ToolState::Done => return None,
    };
    Some(
        div()
            .flex_none()
            .text_size(px(theme::TEXT_XS))
            .text_color(color)
            .child(label)
            .into_any_element(),
    )
}

pub(in crate::ui::transcript) fn tool_color(state: ToolState, ui: UiColors) -> Hsla {
    match state {
        ToolState::Done => ui.text_muted,
        ToolState::Failed => ui.error,
        ToolState::Denied | ToolState::Waiting => ui.warning,
        ToolState::Interrupted => ui.dim,
        ToolState::Streaming | ToolState::Running => ui.accent_text,
    }
}

/// Text in the code font on a quiet background.
/// Code on a faint plate; with no `text` it waits for the caller's children (no empty line on top).
pub(in crate::ui::transcript) fn code_box(text: &str, color: Hsla, ui: UiColors) -> gpui::Div {
    div()
        .px_2()
        .py_1p5()
        .rounded(px(RADIUS_SM))
        .bg(UiColors::tint(ui.foreground, 0.04))
        .font_family(theme::code_font())
        .text_size(px(12.))
        .line_height(px(18.))
        .text_color(color)
        .when(!text.is_empty(), |code| code.child(text.to_string()))
}
