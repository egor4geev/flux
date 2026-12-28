//! Expandable drawer of the progress strip: full question with options/descriptions and step list.

use gpui::prelude::*;
use gpui::{AnyElement, ClickEvent, Context, FontWeight, SharedString, Window, div, px};

use crate::chat::AgentChat;
use crate::model::progress::{
    ProgressActionKind, ProgressQuestion, ProgressSnapshot, ProgressStep, StepState,
};
use crate::ui::cards::{recommended_badge, ringed};
use crate::ui::progress::{click_step, ignores_activating_click, run_action, write_custom_reply};
use flux_base::i18n::tr;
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
    let primary_index = question.options.iter().position(|opt| opt.recommended);
    let buttons = question.options.iter().enumerate().map(|(index, opt)| {
        let primary = loud_primary && primary_index == Some(index);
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
            crate::ui::cards::answer_key(index, primary_index == Some(index), false, cx)
        } else {
            None
        };
        let button = drawer_option_row(
            id,
            opt.label.clone(),
            opt.description.as_deref(),
            opt.recommended,
            primary,
            key,
            ui,
        );
        ringed(button, highlight == Some(index), ui).on_click(cx.listener(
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
        let button = drawer_own_button(id, key, ui);
        ringed(button, highlight == Some(question.options.len()), ui).on_click(cx.listener(
            move |chat, _: &ClickEvent, window, cx| {
                write_custom_reply(chat, &pending_id, window, cx);
            },
        ))
    });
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
                .font_weight(FontWeight::SEMIBOLD)
                .line_height(px(18.))
                .text_color(ui.foreground)
                .child(question.text.clone()),
        )
        .child(
            div()
                .w_full()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(5.))
                .children(buttons),
        )
        .children(own.map(|own| div().w_full().min_w_0().flex().items_center().child(own)))
        .into_any_element()
}

fn drawer_option_row(
    id: SharedString,
    label: String,
    description: Option<&str>,
    recommended: bool,
    primary: bool,
    key: Option<SharedString>,
    ui: UiColors,
) -> gpui::Stateful<gpui::Div> {
    let dark = ui.editor.l < 0.5;
    let (bg, border, hovered) = if primary || recommended {
        let bg = ui
            .editor
            .blend(UiColors::tint(ui.accent, if dark { 0.16 } else { 0.10 }));
        let border = UiColors::tint(ui.accent, if dark { 0.50 } else { 0.46 });
        let hovered = ui
            .editor
            .blend(UiColors::tint(ui.accent, if dark { 0.24 } else { 0.16 }));
        (bg, border, hovered)
    } else {
        (ui.elevated, ui.divider, ui.elevated.blend(ui.hover))
    };
    let desc = description.map(str::trim).filter(|d| !d.is_empty());
    div()
        .id(id)
        .w_full()
        .min_w_0()
        .px(px(10.))
        .py(px(7.))
        .flex()
        .flex_col()
        .gap(px(2.))
        .rounded(px(8.))
        .border_1()
        .border_color(border)
        .bg(bg)
        .cursor_pointer()
        .hover(move |s| s.bg(hovered))
        .active(motion::press)
        .when_some(key, |el, key| {
            el.tooltip(flux_base::components::tooltip(label.clone(), Some(key)))
        })
        .when(recommended, |col| {
            col.child(
                div()
                    .w_full()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .child(recommended_badge(false, ui)),
            )
        })
        .child(
            div()
                .w_full()
                .min_w_0()
                .text_size(px(12.5))
                .font_weight(if recommended {
                    FontWeight::SEMIBOLD
                } else {
                    FontWeight::MEDIUM
                })
                .text_color(ui.foreground)
                .child(label),
        )
        .when_some(desc, |col, desc| {
            col.child(
                div()
                    .w_full()
                    .min_w_0()
                    .text_size(px(theme::TEXT_XS))
                    .text_color(ui.text_muted)
                    .child(desc.to_string()),
            )
        })
}

fn drawer_own_button(
    id: SharedString,
    key: Option<SharedString>,
    ui: UiColors,
) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .h(px(26.))
        .px(px(10.))
        .flex()
        .items_center()
        .gap(px(5.))
        .rounded(px(7.))
        .border_1()
        .border_color(ui.divider)
        .bg(ui.elevated)
        .text_size(px(12.))
        .font_weight(FontWeight::MEDIUM)
        .text_color(ui.text_soft)
        .cursor_pointer()
        .hover(move |s| s.bg(ui.hover).text_color(ui.foreground))
        .active(motion::press)
        .tooltip(flux_base::components::tooltip(
            tr("Write the answer in the message field"),
            key,
        ))
        .child(icon(IconName::Pencil, ui.text_muted).size(px(12.)))
        .child(tr("Your answer…"))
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
