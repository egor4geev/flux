//! Drawing the progress strip docked above the chat composer (part 2.1).

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use gpui::prelude::*;
use gpui::{
    Animation, AnimationExt, AnyElement, ClickEvent, Context, FontWeight, Hsla, SharedString,
    TextRun, Window, canvas, div, font, px,
};

use crate::chat::AgentChat;
use crate::model::progress::{
    ProgressAction, ProgressActionKind, ProgressSnapshot, ProgressStep, StepState, StripKind,
    StripLayout,
};
use crate::ui::cards::{SelectNext, SelectPrevious, ringed, strip_highlight, strip_keys};
use crate::ui::progress::{
    ProgressBarState, dismiss_strip, ignores_activating_click, render_drawer, run_action,
    set_drawer_open, toggle_drawer,
};
use flux_base::components as ui;
use flux_base::i18n::tr;
use flux_base::icons::{IconName, icon};
use flux_base::motion::{self, Appear, TransitionExt};
use flux_base::theme::{self, Theme, UiColors};

const ROW_HEIGHT: f32 = 34.;
const TEXT_SIZE: f32 = 12.5;
const FULL_ROW_HEIGHT: f32 = 42.;

/// Renders the progress strip for `snapshot`, or `None` when the strip is empty/hidden.
pub fn render(
    chat: &AgentChat,
    snapshot: &ProgressSnapshot,
    window: &Window,
    cx: &mut Context<AgentChat>,
) -> Option<AnyElement> {
    if !snapshot.visible {
        return None;
    }
    let ui = Theme::ui(cx);
    let layout = StripLayout::for_width(chat.progress.width.get());
    let expanded = !snapshot.full_board && chat.progress.model.is_expanded();
    let tint = strip_tint(snapshot.kind, ui);
    let bg = ui.editor.blend(UiColors::tint(tint, 0.07));
    let border = ui.island_border.blend(UiColors::tint(tint, 0.22));
    let row = render_header_row(chat, snapshot, layout, expanded, tint, ui, window, cx);
    let drawer = (!snapshot.full_board && snapshot.can_expand).then(|| {
        render_drawer(
            snapshot,
            expanded,
            question_highlight(chat, snapshot, window),
            &chat.progress.disclosure,
            ui,
            window,
            cx,
        )
    });
    let card = div()
        .id("claude-progress-card")
        .relative()
        .w_full()
        .min_w_0()
        .flex()
        .flex_col()
        .bg(bg)
        .border_color(border)
        .when(snapshot.full_board, |card| card.rounded(px(12.)).border_1())
        .when(!snapshot.full_board, |card| {
            card.rounded_t(px(12.))
                .border_t_1()
                .border_l_1()
                .border_r_1()
        })
        .font_family(theme::ui_font())
        .child(row)
        .children(drawer)
        .child(measure_width(chat.progress.width.clone(), cx));
    let card = match snapshot.strip_owns_pending_id.as_deref() {
        Some(id) => question_keys(chat, id, snapshot.steps.len(), cx)
            .child(card)
            .into_any_element(),
        None => card.into_any_element(),
    };
    let docked = div()
        .w_full()
        .min_w_0()
        .when(!snapshot.full_board, |box_| box_.px(px(12.)).pt(px(6.)))
        .child(card);
    Some(Appear::slide(0., 6.).apply("claude-progress-appear", docked))
}

/// Whether the strip's question and its answers fit in its line. One that doesn't is read and
/// answered in the drawer.
pub fn question_fits(
    state: &ProgressBarState,
    snapshot: &ProgressSnapshot,
    window: &Window,
) -> bool {
    let Some(question) = &snapshot.question else {
        return true;
    };
    let measure = |text: &str, weight: FontWeight| {
        let line = text.replace('\n', " ");
        let mut font = font(theme::ui_font());
        font.weight = weight;
        let run = TextRun {
            len: line.len(),
            font,
            color: gpui::black(),
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let text_system = window.text_system();
        f32::from(
            text_system
                .shape_line(line.into(), px(TEXT_SIZE), &[run], None)
                .width,
        )
    };
    let answers: Vec<f32> = question
        .options
        .iter()
        .map(|option| measure(&option.label, FontWeight::MEDIUM))
        .collect();
    let text = measure(&question.text, FontWeight::NORMAL);
    StripLayout::question_fits(state.width.get(), snapshot.steps.len(), text, &answers)
}

/// The strip with the keys of its question. The arrows unfold it first: the answers it has no room
/// for and the user's own one are in the drawer.
fn question_keys(
    chat: &AgentChat,
    id: &str,
    step_count: usize,
    cx: &mut Context<AgentChat>,
) -> gpui::Stateful<gpui::Div> {
    strip_keys(chat, id, cx)
        .capture_action(cx.listener(move |chat, _: &SelectNext, _, cx| {
            set_drawer_open(chat, true, step_count, cx);
        }))
        .capture_action(cx.listener(move |chat, _: &SelectPrevious, _, cx| {
            set_drawer_open(chat, true, step_count, cx);
        }))
}

#[allow(clippy::too_many_arguments)]
fn render_header_row(
    chat: &AgentChat,
    snapshot: &ProgressSnapshot,
    layout: StripLayout,
    expanded: bool,
    tint: Hsla,
    ui: UiColors,
    window: &Window,
    cx: &mut Context<AgentChat>,
) -> AnyElement {
    let main = render_main_section(snapshot, layout, expanded, tint, ui, cx);
    let folded = !question_fits(&chat.progress, snapshot, window);
    let highlight = question_highlight(chat, snapshot, window);
    let acts = render_actions(snapshot, folded, expanded, highlight, ui, cx);
    let tail = render_tail_button(chat, snapshot, expanded, ui, window, cx);
    div()
        .w_full()
        .min_w_0()
        .h(px(if snapshot.full_board {
            FULL_ROW_HEIGHT
        } else {
            ROW_HEIGHT
        }))
        .pl(px(2.))
        .pr(px(5.))
        .flex()
        .items_center()
        .gap(px(4.))
        .text_size(px(TEXT_SIZE))
        .child(main)
        .children(acts)
        .children(tail)
        .into_any_element()
}

fn render_main_section(
    snapshot: &ProgressSnapshot,
    layout: StripLayout,
    expanded: bool,
    tint: Hsla,
    ui: UiColors,
    cx: &mut Context<AgentChat>,
) -> AnyElement {
    let asking = snapshot.question.is_some();
    let show_steps = snapshot.steps.len() > 1 && !(asking && layout != StripLayout::Wide);
    let show_title = snapshot.title.is_some()
        && !asking
        && (layout == StripLayout::Wide || snapshot.text.is_empty());
    let show_side = snapshot.side.is_some() && !asking && layout != StripLayout::Compact;
    let step_count = snapshot.steps.len();
    let clickable = snapshot.can_expand || snapshot.full_board;
    let full = snapshot.full_board;

    div()
        .id("claude-progress-main")
        .flex_1()
        .min_w_0()
        .h_full()
        .pl(px(11.))
        .pr(px(6.))
        .flex()
        .items_center()
        .gap(px(10.))
        .rounded(px(9.))
        .when(clickable, |el| {
            el.cursor_pointer()
                .on_click(cx.listener(move |chat, _: &ClickEvent, window, cx| {
                    if full {
                        run_action(
                            chat,
                            ProgressActionKind::ReturnToChat,
                            step_count,
                            window,
                            cx,
                        );
                    } else {
                        toggle_drawer(chat, step_count, cx);
                    }
                }))
        })
        .child(leading_mark(snapshot.kind, tint))
        .when(show_steps, |el| {
            el.child(render_step_dashes(&snapshot.steps, layout, ui))
        })
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .items_center()
                .gap(px(8.))
                .when(show_title, |el| {
                    el.child(
                        div()
                            .flex_none()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(ui.foreground)
                            .child(snapshot.title.clone().unwrap_or_default()),
                    )
                })
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_color(if asking { ui.foreground } else { ui.text_soft })
                        .child(if asking && expanded {
                            tr("Question").into()
                        } else {
                            snapshot.text.clone()
                        }),
                ),
        )
        .when(show_side, |el| {
            el.child(
                div()
                    .flex_none()
                    .text_color(ui.text_muted)
                    .child(snapshot.side.clone().unwrap_or_default()),
            )
        })
        .into_any_element()
}

fn strip_tint(kind: StripKind, ui: UiColors) -> Hsla {
    match kind {
        StripKind::Busy => ui.accent,
        StripKind::Wait => ui.warning,
        StripKind::Bad => ui.error,
        StripKind::Done => ui.success,
        StripKind::Calm => ui.dim,
    }
}

/// Leading indicator: icon for wait/bad/done, pulsing dot while busy (respecting Reduce Motion),
/// static dot when calm. Never schedules animation frames at rest.
fn leading_mark(kind: StripKind, tint: Hsla) -> AnyElement {
    let inner = match kind {
        StripKind::Wait => icon(IconName::Question, tint)
            .size(px(15.))
            .into_any_element(),
        StripKind::Bad => icon(IconName::Warning, tint)
            .size(px(15.))
            .into_any_element(),
        StripKind::Done => icon(IconName::CheckCircle, tint)
            .size(px(15.))
            .into_any_element(),
        StripKind::Busy => {
            let dot = div().size(px(7.)).rounded_full().bg(tint);
            if motion::enabled() {
                dot.with_animation(
                    "claude-progress-beat",
                    Animation::new(Duration::from_millis(1800)).repeat(),
                    |dot, delta| dot.opacity(0.35 + 0.65 * (1. - (2. * delta - 1.).abs())),
                )
                .into_any_element()
            } else {
                dot.into_any_element()
            }
        }
        StripKind::Calm => div()
            .size(px(7.))
            .rounded_full()
            .bg(tint)
            .into_any_element(),
    };
    div()
        .flex_none()
        .size(px(15.))
        .flex()
        .items_center()
        .justify_center()
        .child(inner)
        .into_any_element()
}

fn render_step_dashes(steps: &[ProgressStep], layout: StripLayout, ui: UiColors) -> AnyElement {
    let compact = layout == StripLayout::Compact;
    div()
        .flex_none()
        .flex()
        .items_center()
        .gap(px(3.))
        .children(steps.iter().enumerate().map(|(index, step)| {
            let target_w = match (compact, step.state == StepState::Run) {
                (true, true) => 13.,
                (true, false) => 7.,
                (false, true) => 25.,
                (false, false) => 15.,
            };
            let color = match step.state {
                StepState::Done | StepState::Run => ui.accent,
                StepState::Bad => ui.error,
                StepState::Stop => ui.warning,
                StepState::Next => UiColors::tint(ui.foreground, 0.16),
            };
            let tip = format!(
                "{} · {}",
                step.name,
                step.note.as_deref().unwrap_or_else(|| step.state.label())
            );
            div()
                .id(("claude-progress-dash", index))
                .h(px(20.))
                .flex()
                .items_center()
                .tooltip(ui::tooltip(tip, None))
                .with_transition(
                    ("claude-progress-dash-w", index),
                    target_w,
                    motion::SMOOTH,
                    move |wrap, width| {
                        wrap.w(px(width))
                            .child(div().w_full().h(px(4.)).rounded(px(2.)).bg(color))
                    },
                )
        }))
        .into_any_element()
}

/// The answer of the strip's question the keys are on.
pub(in crate::ui::progress) fn question_highlight(
    chat: &AgentChat,
    snapshot: &ProgressSnapshot,
    window: &Window,
) -> Option<usize> {
    strip_highlight(chat, snapshot.strip_owns_pending_id.as_deref()?, window)
}

fn render_actions(
    snapshot: &ProgressSnapshot,
    folded: bool,
    expanded: bool,
    highlight: Option<usize>,
    ui: UiColors,
    cx: &mut Context<AgentChat>,
) -> Option<AnyElement> {
    let asking = snapshot.question.is_some();
    // The answers have no room here: «Reply» opens the drawer with them.
    let folded = asking && folded;
    let hide_inline_options = asking && (expanded || folded);
    let step_count = snapshot.steps.len();
    let mut buttons: Vec<AnyElement> = Vec::new();
    for (index, action) in snapshot.actions.iter().enumerate() {
        if hide_inline_options && action.wide_only {
            continue;
        }
        let button = render_action_button(index, action, asking, step_count, ui, cx);
        let on_keys = highlight == Some(index) && action.wide_only && !action.primary;
        buttons.push(ringed(button, on_keys, ui).into_any_element());
    }
    if folded && !expanded {
        let reply = ProgressAction {
            label: tr("Reply").to_string(),
            primary: snapshot.loud_primary,
            kind: ProgressActionKind::ExpandQuestion,
            wide_only: false,
            board_look: false,
        };
        buttons.insert(
            0,
            render_action_button(99, &reply, false, step_count, ui, cx).into_any_element(),
        );
    }
    if buttons.is_empty() {
        return None;
    }
    Some(
        div()
            .flex_none()
            .flex()
            .items_center()
            .gap(px(5.))
            .children(buttons)
            .into_any_element(),
    )
}

fn render_action_button(
    index: usize,
    action: &ProgressAction,
    compact_board_icon: bool,
    step_count: usize,
    ui: UiColors,
    cx: &mut Context<AgentChat>,
) -> gpui::Stateful<gpui::Div> {
    let kind = action.kind.clone();
    let icon_name = match kind {
        ProgressActionKind::ShowBoard => Some(IconName::Easel),
        ProgressActionKind::ReturnToChat => Some(IconName::Chat),
        _ => None,
    };
    let icon_only = action.board_look && compact_board_icon;
    let id = SharedString::from(format!("claude-progress-act-{index}"));
    let mut btn = div()
        .id(id)
        .h(px(25.))
        .px(px(if icon_only { 7. } else { 10. }))
        .flex()
        .items_center()
        .gap(px(6.))
        .rounded(px(7.))
        .text_size(px(TEXT_SIZE))
        .font_weight(FontWeight::MEDIUM)
        .cursor_pointer()
        .active(motion::press)
        .on_click(cx.listener(move |chat, event: &ClickEvent, window, cx| {
            if !ignores_activating_click(event) {
                run_action(chat, kind.clone(), step_count, window, cx);
            }
        }));
    if action.primary {
        btn = btn
            .bg(ui.accent)
            .text_color(ui.accent_label())
            .hover(move |s| s.opacity(0.92));
    } else if action.board_look {
        btn = btn
            .bg(ui.elevated)
            .border_1()
            .border_color(UiColors::tint(ui.accent, 0.38))
            .text_color(ui.accent_text)
            .hover(move |s| s.bg(ui.hover));
    } else {
        btn = btn
            .bg(ui.elevated)
            .border_1()
            .border_color(ui.divider)
            .text_color(ui.foreground)
            .hover(move |s| s.bg(ui.hover));
    }
    if let ProgressActionKind::PendingOption { index, .. } = action.kind {
        let key = crate::ui::cards::answer_key(index, action.primary, false, cx);
        btn = btn.tooltip(ui::tooltip(action.label.clone(), key));
    } else if action.board_look {
        btn = btn.tooltip(ui::tooltip(action.label.clone(), None));
    }
    if let Some(glyph) = icon_name {
        let color = if action.primary {
            ui.accent_label()
        } else if action.board_look {
            ui.accent_text
        } else {
            ui.text_soft
        };
        btn = btn.child(icon(glyph, color).size(px(13.)));
    }
    if !icon_only {
        btn = btn.child(action.label.clone());
    }
    btn
}

fn render_tail_button(
    chat: &AgentChat,
    snapshot: &ProgressSnapshot,
    expanded: bool,
    ui: UiColors,
    window: &Window,
    cx: &mut Context<AgentChat>,
) -> Option<AnyElement> {
    if snapshot.can_dismiss {
        let steps = snapshot.steps.clone();
        return Some(
            ui::icon_button("claude-progress-close", IconName::Close, ui)
                .size(px(25.))
                .flex_none()
                .tooltip(ui::tooltip(tr("Dismiss"), None))
                .on_click(cx.listener(move |chat, _: &ClickEvent, _, cx| {
                    dismiss_strip(chat, steps.clone(), cx)
                }))
                .into_any_element(),
        );
    }
    if !snapshot.can_expand {
        return None;
    }
    let step_count = snapshot.steps.len();
    let openness = chat.progress.disclosure.chevron(&(), expanded, window);
    let tip = if expanded {
        tr("Collapse")
    } else {
        tr("Details")
    };
    Some(
        div()
            .id("claude-progress-fold")
            .flex_none()
            .size(px(25.))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(7.))
            .cursor_pointer()
            .hover(move |s| s.bg(ui.hover))
            .active(motion::press)
            .tooltip(ui::tooltip(tip, None))
            .on_click(cx.listener(move |chat, _: &ClickEvent, _, cx| {
                toggle_drawer(chat, step_count, cx);
            }))
            .child(fold_chevron(openness, ui.text_muted).size(px(12.)))
            .into_any_element(),
    )
}

/// Upward chevron when collapsed, flipping 180° down as the drawer opens.
fn fold_chevron(openness: f32, color: Hsla) -> gpui::Svg {
    if openness <= 0. {
        return icon(IconName::ChevronUp, color);
    }
    if openness >= 1. {
        return icon(IconName::ChevronDown, color);
    }
    icon(IconName::ChevronUp, color).with_transformation(gpui::Transformation::rotate(
        gpui::radians(openness * std::f32::consts::PI),
    ))
}

/// Measures the strip's width during layout and notifies only when crossing a responsive tier.
fn measure_width(cell: Rc<Cell<f32>>, cx: &Context<AgentChat>) -> impl IntoElement {
    let weak = cx.weak_entity();
    canvas(
        move |bounds, _, cx| {
            let next = f32::from(bounds.size.width);
            if next <= 0. {
                return;
            }
            let prev = cell.replace(next);
            if StripLayout::for_width(prev) != StripLayout::for_width(next) {
                weak.update(cx, |_, cx| cx.notify()).ok();
            }
        },
        |_, _, _, _| {},
    )
    .absolute()
    .inset_0()
}
