use std::time::Duration;

use flux_agent::{Entry, EntryId, EntryKind, ToolCall, ToolState};
use gpui::prelude::*;
use gpui::{
    Animation, AnimationExt, AnyElement, BoxShadow, Context, Div, FontWeight, Hsla, Stateful, Svg,
    Transformation, div, linear_color_stop, linear_gradient, point, px, radians,
};

use crate::agents::chat::ClaudeChat;
use crate::agents::model::transcript::{FoldKey, group_summary, plugin_group_title, plugin_icon};
use crate::agents::ui::transcript::{CARD_RADIUS, Redraw, Renderer};
use crate::base::components::{self as ui, RADIUS_SM};
use crate::base::icons::{self, IconName, icon, source_icon};
use crate::base::motion::{self, TransitionExt};
use crate::base::theme::{self, UiColors};
use crate::i18n::{tr, trn};

/// Claude's avatar, and the room its side of the conversation keeps for it.
pub(in crate::agents::ui::transcript) const AVATAR: f32 = 26.;

// --- Small elements ---

/// The session's agent avatar: its glyph on a circle of its brand color, slightly deeper toward
/// the bottom-right corner (or a tinted circular badge for Gemini and monochrome ChatGPT).
pub(in crate::agents::ui::transcript) fn avatar(
    descriptor: &flux_agent::AgentDescriptor,
    ui: UiColors,
) -> AnyElement {
    if matches!(
        descriptor.icon,
        flux_agent::AgentIcon::Gemini | flux_agent::AgentIcon::ChatGpt
    ) {
        return crate::base::icons::agent_avatar_tile(descriptor, AVATAR, 15., AVATAR / 2., ui)
            .into_any_element();
    }
    let brand = crate::base::icons::agent_brand_color(descriptor, ui);
    let deeper = gpui::Hsla {
        l: (brand.l - 0.08).max(0.),
        ..brand
    };
    div()
        .size(px(AVATAR))
        .rounded(px(AVATAR / 2.))
        .flex()
        .items_center()
        .justify_center()
        .bg(linear_gradient(
            135.,
            linear_color_stop(brand, 0.),
            linear_color_stop(deeper, 1.),
        ))
        .shadow(vec![BoxShadow {
            color: UiColors::tint(brand, 0.35),
            offset: point(px(0.), px(2.)),
            blur_radius: px(8.),
            spread_radius: px(0.),
        }])
        .child(icons::agent_icon(descriptor, ui.on_accent, 14.))
        .into_any_element()
}

/// A subagent's avatar in its conversation: the agent icon on a blue-to-indigo gradient.
pub(in crate::agents::ui::transcript) fn agent_avatar(ui: UiColors) -> AnyElement {
    div()
        .size(px(AVATAR))
        .rounded(px(AVATAR / 2.))
        .flex()
        .items_center()
        .justify_center()
        .bg(linear_gradient(
            135.,
            linear_color_stop(ui.blue, 0.),
            linear_color_stop(ui.accent, 1.),
        ))
        .child(icon(IconName::Agent, ui.on_accent).size(px(14.)))
        .into_any_element()
}

/// A card's tile: the step's icon on its tint (a pulse while it runs).
pub(in crate::agents::ui::transcript) fn tile(
    name: IconName,
    color: Hsla,
    running: bool,
    pulse_id: impl Into<gpui::ElementId>,
    ui: UiColors,
) -> AnyElement {
    div()
        .flex_none()
        .size(px(22.))
        .rounded(px(6.))
        .flex()
        .items_center()
        .justify_center()
        .bg(UiColors::tint(color, 0.14))
        .child(if running {
            pulse(pulse_id, ui).into_any_element()
        } else {
            icon(name, color).size(px(13.)).into_any_element()
        })
        .into_any_element()
}

/// The `!` of a shell command.
pub(in crate::agents::ui::transcript) fn bang_badge(ui: UiColors) -> AnyElement {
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
pub(in crate::agents::ui::transcript) fn counts_label(
    added: usize,
    removed: usize,
    ui: UiColors,
) -> AnyElement {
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
pub(in crate::agents::ui::transcript) fn small_button(
    id: impl Into<gpui::ElementId>,
    name: IconName,
    ui: UiColors,
) -> Stateful<Div> {
    small_button_frame(id, ui).child(icon(name, ui.text_muted).size(px(13.)))
}

/// [`small_button`] without its icon.
pub(in crate::agents::ui::transcript) fn small_button_frame(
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
pub(in crate::agents::ui::transcript) fn note_copied(
    chat: &mut ClaudeChat,
    id: EntryId,
    cx: &mut Context<ClaudeChat>,
) {
    let mut copied = ui::Copied::default();
    copied.now(cx);
    chat.shown_transcript_mut().copied = Some((id, copied));
}

/// The icon of a copy button, `size` pixels: the copy icon (`idle`) and, a moment after a click,
/// the check mark (`done`) crossfade ([`motion::FADE`]). The button's id keeps the fade.
pub(in crate::agents::ui::transcript) fn copy_icon(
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
pub(in crate::agents::ui::transcript) fn pulse(
    id: impl Into<gpui::ElementId>,
    ui: UiColors,
) -> AnyElement {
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
pub(in crate::agents::ui::transcript) fn chevron(expanded: bool, ui: UiColors) -> impl IntoElement {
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
pub(in crate::agents::ui::transcript) fn state_mark(
    state: ToolState,
    ui: UiColors,
) -> Option<AnyElement> {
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

pub(in crate::agents::ui::transcript) fn tool_color(state: ToolState, ui: UiColors) -> Hsla {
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
pub(in crate::agents::ui::transcript) fn code_box(
    text: &str,
    color: Hsla,
    ui: UiColors,
) -> gpui::Div {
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

/// The shared disclosure for a group of tools, including its error and approval indicators.
pub(in crate::agents::ui::transcript) fn group_header(
    renderer: &Renderer<'_>,
    id: EntryId,
    shown: &[&Entry],
    live: bool,
    failed: usize,
    waiting: bool,
    open: bool,
) -> impl IntoElement {
    let ui = renderer.ui;
    // A plugin's steps: its icon and name, how many.
    let plugin = shown.first().and_then(|entry| match &entry.kind {
        EntryKind::Tool(tool) => renderer.plugin_tools.of_step(&tool.name),
        _ => None,
    });
    let leading = if live {
            pulse(("claude-group-pulse", id), ui).into_any_element()
        } else if plugin.is_some() {
            source_icon(&plugin_icon(plugin), ui.dim)
                .size(px(13.))
                .into_any_element()
        } else if shown.iter().all(|entry| matches!(&entry.kind, EntryKind::Tool(tool) if matches!(tool.call, ToolCall::Command { .. }))) {
            icon(IconName::Terminal, ui.success).size(px(14.)).into_any_element()
        } else {
            icon(IconName::Sparkle, ui.dim)
                .size(px(13.))
                .into_any_element()
        };
    let count = shown
        .iter()
        .filter(|entry| matches!(entry.kind, EntryKind::Tool(_)))
        .count();
    let title = match plugin {
        Some(plugin) => plugin_group_title(&plugin.plugin_name, count),
        None if count > 1 => format!("{} · {count}", tr("Call chain")),
        None => group_summary(shown),
    };
    let chat = renderer.chat.clone();
    div()
        .id(("claude-group", id))
        .h(px(28.))
        .m(px(1.))
        .px(px(9.))
        .rounded(px(CARD_RADIUS - 2.))
        .flex()
        .items_center()
        .gap(px(8.))
        .text_size(px(theme::TEXT_SM))
        .text_color(ui.text_muted)
        .cursor_pointer()
        .hover(move |style| style.bg(ui.hover))
        .child(
            div()
                .flex_none()
                .w(px(14.))
                .flex()
                .justify_center()
                .child(leading),
        )
        .child(div().flex_1().min_w_0().truncate().child(title))
        .when(failed > 0, |row| {
            row.child(
                div()
                    .flex_none()
                    .text_size(px(theme::TEXT_XS))
                    .text_color(ui.error)
                    .child(trn(failed, "{n} error", "{n} errors")),
            )
        })
        .when(waiting, |row| {
            row.children(state_mark(ToolState::Waiting, ui))
        })
        .child(chevron(open, ui))
        .on_click(move |_, _, cx| {
            chat.update(cx, |chat, cx| {
                let transcript = chat.shown_transcript_mut();
                transcript.opened.insert(id, !open);
                transcript.fold(FoldKey::Group(id), !open, Redraw::Frame);
                transcript.invalidate();
                cx.notify();
            })
            .ok();
        })
}
