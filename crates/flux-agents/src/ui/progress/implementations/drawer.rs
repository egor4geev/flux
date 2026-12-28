//! Expandable drawer of the progress strip: full question with options/descriptions and step list.

use gpui::prelude::*;
use gpui::{AnyElement, ClickEvent, Context, FontWeight, SharedString, Window, div, px};

use crate::chat::AgentChat;
use crate::model::progress::{
    ProgressActionKind, ProgressQuestion, ProgressSnapshot, ProgressStep, StepState,
};
use crate::ui::cards::ringed;
use crate::ui::progress::{click_step, ignores_activating_click, run_action, write_custom_reply};
use flux_base::i18n::{tr, trf};
use flux_base::icons::{IconName, icon};
use flux_base::motion::{self, Disclosure, glide_height, unfold_style};
use flux_base::theme::{self, UiColors};

const DRAWER_MAX_HEIGHT: f32 = 240.;
/// In a low window the drawer leaves room for the message field, the tabs and the status bar.
const DRAWER_MIN_HEIGHT: f32 = 96.;
const AROUND_DRAWER: f32 = 285.;

/// Smoothly expanding/collapsing drawer (`motion::glide_height`, zero frames at rest).
pub(in crate::ui::progress) fn render_drawer(
    snapshot: &ProgressSnapshot,
    expanded: bool,
    highlight: Option<usize>,
    disclosure: &Disclosure<()>,
    ui: UiColors,
    window: &Window,
    cx: &mut Context<AgentChat>,
) -> AnyElement {
    let body = if !expanded {
        div().into_any_element()
    } else {
        let question = snapshot.question.as_ref().map(|q| {
            render_question_block(
                q,
                snapshot.loud_primary,
                highlight,
                snapshot.steps.len(),
                ui,
                cx,
            )
        });
        let steps = (snapshot.steps.len() > 1).then(|| {
            div().flex().flex_col().pt(px(2.)).pb(px(6.)).children(
                snapshot.steps.iter().enumerate().map(|(index, step)| {
                    let row = render_step_row(index, step, ui, cx);
                    unfold_style(row, disclosure.unfold(index, window))
                }),
            )
        });
        let room = f32::from(window.viewport_size().height) - AROUND_DRAWER;
        let height = room.clamp(DRAWER_MIN_HEIGHT, DRAWER_MAX_HEIGHT);
        div()
            .id("claude-progress-list")
            .w_full()
            .min_w_0()
            .max_h(px(height))
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .border_t_1()
            .border_color(ui.divider)
            .children(question)
            .children(steps)
            .into_any_element()
    };
    glide_height("claude-progress-more", body).into_any_element()
}

fn render_question_block(
    question: &ProgressQuestion,
    loud_primary: bool,
    highlight: Option<usize>,
    step_count: usize,
    ui: UiColors,
    cx: &mut Context<AgentChat>,
) -> AnyElement {
    let primary_index = question
        .options
        .iter()
        .position(|opt| opt.recommended)
        .unwrap_or(0);
    let buttons = question.options.iter().enumerate().map(|(index, opt)| {
        let primary = loud_primary && index == primary_index;
        let kind = if question.from_session {
            ProgressActionKind::PendingOption {
                pending_id: question.id.clone(),
                index,
            }
        } else {
            ProgressActionKind::CustomOption {
                question_id: question.id.clone(),
                index,
            }
        };
        let id = SharedString::from(format!("claude-progress-ask-opt-{}-{index}", question.id));
        let key = if question.from_session {
            crate::ui::cards::answer_key(index, index == primary_index, false, cx)
        } else {
            None
        };
        let button = drawer_button(id, opt.label.clone(), primary, key, ui);
        ringed(button, highlight == Some(index) && !primary, ui).on_click(cx.listener(
            move |chat, event: &ClickEvent, window, cx| {
                if !ignores_activating_click(event) {
                    run_action(chat, kind.clone(), step_count, window, cx);
                }
            },
        ))
    });
    let own = (question.allows_custom_answer && question.from_session).then(|| {
        let pending_id = question.id.clone();
        let id = SharedString::from(format!("claude-progress-ask-own-{}", question.id));
        let key = crate::ui::cards::answer_key(question.options.len(), false, false, cx);
        let button = drawer_button(id, tr("Your answer…").to_string(), false, key, ui);
        ringed(button, highlight == Some(question.options.len()), ui).on_click(cx.listener(
            move |chat, _: &ClickEvent, window, cx| {
                write_custom_reply(chat, &pending_id, window, cx);
            },
        ))
    });
    let hints = option_hints(question);
    div()
        .w_full()
        .min_w_0()
        .px(px(12.))
        .pt(px(8.))
        .pb(px(10.))
        .flex()
        .flex_col()
        .gap(px(8.))
        .child(
            div()
                .w_full()
                .min_w_0()
                .text_size(px(12.5))
                .line_height(px(18.))
                .text_color(ui.foreground)
                .child(question.text.clone()),
        )
        .child(
            div()
                .w_full()
                .min_w_0()
                .flex()
                .flex_wrap()
                .gap(px(6.))
                .children(buttons)
                .children(own),
        )
        .when(!hints.is_empty(), |col| {
            col.child(
                div()
                    .w_full()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .text_size(px(theme::TEXT_XS))
                    .text_color(ui.text_muted)
                    .children(hints),
            )
        })
        .into_any_element()
}

/// What the options mean, a line each.
fn option_hints(question: &ProgressQuestion) -> Vec<gpui::Div> {
    question
        .options
        .iter()
        .filter_map(|opt| {
            let desc = opt.description.as_deref()?;
            let line = if opt.recommended {
                trf("Recommended: “{0}” — {1}", &[&opt.label, &desc])
            } else {
                trf("“{0}” — {1}", &[&opt.label, &desc])
            };
            Some(div().w_full().min_w_0().child(line))
        })
        .collect()
}

fn drawer_button(
    id: SharedString,
    label: String,
    primary: bool,
    key: Option<SharedString>,
    ui: UiColors,
) -> gpui::Stateful<gpui::Div> {
    let base = div()
        .id(id)
        .max_w_full()
        .h(px(25.))
        .px(px(10.))
        .flex()
        .items_center()
        .rounded(px(7.))
        .text_size(px(12.5))
        .font_weight(FontWeight::MEDIUM)
        .cursor_pointer()
        .active(motion::press)
        // One line, as a card's answers (`blocks::answer_with`): the tooltip has the whole text.
        .whitespace_nowrap()
        .text_ellipsis()
        .overflow_hidden()
        .tooltip(flux_base::components::tooltip(label.clone(), key))
        .child(label);
    if primary {
        base.bg(ui.accent)
            .text_color(ui.accent_label())
            .hover(move |s| s.opacity(0.92))
    } else {
        base.bg(ui.elevated)
            .border_1()
            .border_color(ui.divider)
            .text_color(ui.foreground)
            .hover(move |s| s.bg(ui.hover))
    }
}

fn render_step_row(
    index: usize,
    step: &ProgressStep,
    ui: UiColors,
    cx: &mut Context<AgentChat>,
) -> gpui::Stateful<gpui::Div> {
    let dot = match step.state {
        StepState::Done => div().size(px(9.)).rounded_full().bg(ui.accent),
        StepState::Run => div()
            .size(px(9.))
            .rounded_full()
            .border(px(2.5))
            .border_color(ui.accent),
        StepState::Bad => div().size(px(9.)).rounded_full().bg(ui.error),
        StepState::Stop => div().size(px(9.)).rounded_full().bg(ui.warning),
        StepState::Next => div()
            .size(px(9.))
            .rounded_full()
            .border(px(1.5))
            .border_color(ui.dim),
    };
    let name_color = match step.state {
        StepState::Run | StepState::Bad => ui.foreground,
        _ => ui.text_soft,
    };
    let note_color = match step.state {
        StepState::Bad => ui.error,
        StepState::Stop => ui.warning,
        _ => ui.text_muted,
    };
    let note = step
        .note
        .clone()
        .unwrap_or_else(|| step.state.label().to_string());
    let agent_icon = step.agent.as_deref().and_then(agent_glyph);
    let target = step.target.clone();
    div()
        .id(("claude-progress-step", index))
        .w_full()
        .min_w_0()
        .h(px(28.))
        .px(px(11.))
        .flex()
        .items_center()
        .gap(px(9.))
        .text_size(px(12.5))
        .when(target.is_some(), |row| {
            row.cursor_pointer().hover(move |s| s.bg(ui.hover))
        })
        .when_some(target, |row, target| {
            row.on_click(cx.listener(move |chat, _: &ClickEvent, window, cx| {
                click_step(chat, target.clone(), window, cx);
            }))
        })
        .child(div().flex_none().mx(px(3.)).child(dot))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_color(name_color)
                .when(
                    matches!(step.state, StepState::Run | StepState::Bad),
                    |el| el.font_weight(FontWeight::MEDIUM),
                )
                .child(step.name.clone()),
        )
        .children(agent_icon.map(|glyph| icon(glyph, ui.text_muted).size(px(13.)).flex_none()))
        .child(
            div()
                .flex_none()
                .max_w(px(180.))
                .truncate()
                .text_size(px(12.))
                .text_color(note_color)
                .child(note),
        )
}

fn agent_glyph(id: &str) -> Option<IconName> {
    match id {
        "claude" => Some(IconName::Claude),
        "gemini" => Some(IconName::Gemini),
        "chatgpt" | "codex" => Some(IconName::ChatGpt),
        _ => None,
    }
}
