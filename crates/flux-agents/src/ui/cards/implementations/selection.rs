use flux_agent::Session;
use flux_agent::session::{Pending, PendingKind};
use flux_plugin::api::tools::{ConfirmChoice, Confirmation};
use gpui::prelude::*;
use gpui::{
    AnyElement, ClickEvent, Context, Div, Entity, FocusHandle, FontWeight, SharedString, Stateful,
    Window, div, px,
};

use crate::api::PluginTool;
use crate::chat::AgentChat;
use crate::model::cards::{activating, rows};
use crate::model::composer::mode_label;
use crate::session::AgentSession;
use crate::ui::blocks::{AnswerLook, answer_button, answer_row};
use crate::ui::cards::{
    CardsState, Confirm, Dismiss, NOTE_MAX_HEIGHT, TakeRecommended, answer_key, answer_keys,
    render_answered, render_buttons, render_edit_preview, render_header, render_hints,
    render_options, render_plan, render_question_footer, render_question_text, render_run_card,
    render_strip, render_tool_details, run_card_fit, takes_picks, type_into_message,
};
use flux_base::components as ui;
use flux_base::icons::{IconName, IconSource, icon, source_icon};
use flux_base::theme::{self, UiColors};

/// How much of the window a plan takes before it scrolls.
const PLAN_SHARE: f32 = 0.42;

/// What a card has besides its body: the head, the answers and the gaps.
const AROUND_BODY: f32 = 112.;
/// A body lower than this says nothing.
const BODY_LEAST: f32 = 84.;
/// The same of a command, an edit or a plan, whose answers may take three rows.
const DETAILS_LEAST: f32 = 60.;

/// The rows of the card with the keyboard.
pub(in crate::ui::cards) const ROWS_CONTEXT: &str = "ClaudeCardRows";

pub(in crate::ui::cards) const PREVIEW_MAX_HEIGHT: f32 = 180.;

/// What the agent asks: who and what about, the details, the answers. No frame: it is a part of
/// the conversation, waiting at its end.
#[allow(clippy::too_many_arguments)]
pub(in crate::ui::cards) fn render_card(
    state: &mut CardsState,
    session: &Entity<AgentSession>,
    pending: &Pending,
    model: &Session,
    folded: usize,
    room: Option<f32>,
    keyboard: bool,
    focus: &FocusHandle,
    ui: UiColors,
    window: &mut Window,
    cx: &mut Context<AgentChat>,
) -> AnyElement {
    let cwd = model.info.cwd.clone();
    let id = pending.id.as_str();
    let agent_name = session.read(cx).descriptor().name.clone();
    let mode = mode_label(&model.info.available_modes, &model.info.mode);
    let focused = keyboard && focus.is_focused(window);
    if let Some(approval) = session.read(cx).approval(id).cloned() {
        let fit = run_card_fit(state, pending, &approval, model, folded, window);
        state.crowded |= keyboard && !fit.strip;
        state.tight |= fit.tight;
        let sight = keyboard.then(|| (state.sight.clone(), state.chat.clone()));
        let card = &*state.cards.entry(pending.id.clone()).or_default();
        return render_run_card(
            pending, &approval, model, card, fit, sight, focus, ui, window, cx,
        );
    }
    let card = &*state.cards.entry(pending.id.clone()).or_default();
    let header = render_header(pending, &agent_name, &mode, card.step, &cwd, ui, cx);
    // Beside folded questions the body gives way, so that the answers stay in sight.
    let body_most = room.map(|room| body_beside(room, &pending.kind));
    let body: Option<AnyElement> = match &pending.kind {
        PendingKind::Tool => render_tool_details(pending, &cwd, ui),
        PendingKind::Edit(proposal) => Some(render_edit_preview(proposal, ui)),
        PendingKind::Plan { .. } => {
            let height = window.viewport_size().height * PLAN_SHARE;
            let height = body_most.map_or(height, |most| height.min(px(most)));
            let plan = state.plans.get(id);
            plan.map(|blocks| render_plan(id, blocks, height, cx))
        }
        PendingKind::Questions(_) => None,
    };
    let body = match (body_most, &pending.kind) {
        (Some(most), PendingKind::Tool | PendingKind::Edit(_)) => {
            body.map(|body| scrolling(id, body, most))
        }
        _ => body,
    };
    let answers = answer_keys(id, keyboard, focus, cx);
    let answers = match &pending.kind {
        PendingKind::Questions(questions) => {
            let ordinary = (f32::from(window.viewport_size().height) - 375.).clamp(84., 460.);
            let most = body_most.map_or(ordinary, |most| ordinary.min(most));
            render_questions_section(id, questions, card, focused, answers, most, ui, cx)
        }
        _ => {
            let rows = rows(pending, &cwd);
            answers
                .child(render_buttons(pending, &rows, card, focused, None, ui, cx))
                .into_any_element()
        }
    };
    let shown = SharedString::from(format!("claude-card-{id}"));
    let is_question = matches!(pending.kind, PendingKind::Questions(_));
    let id = id.to_string();
    div()
        .id(shown)
        .flex_none()
        .w_full()
        .min_w_0()
        .flex()
        .flex_col()
        .gap(px(if is_question { 10. } else { 8. }))
        .when(is_question, |card| {
            card.px(px(14.))
                .py(px(12.))
                .rounded(px(12.))
                .bg(ui.editor.blend(UiColors::tint(ui.accent, 0.04)))
                .border_1()
                .border_color(ui.island_border.blend(UiColors::tint(ui.accent, 0.22)))
        })
        .on_mouse_down(
            gpui::MouseButton::Left,
            cx.listener(move |chat, _, window, cx| {
                chat.cards.keyboard = Some(id.clone());
                if let Some(focus) = &chat.cards.focus {
                    window.focus(focus);
                }
                cx.notify();
            }),
        )
        .child(header)
        .children(body)
        .child(answers)
        .into_any_element()
}

/// How high the body of a card is with `room` for the whole of it.
fn body_beside(room: f32, kind: &PendingKind) -> f32 {
    let least = match kind {
        PendingKind::Questions(_) => BODY_LEAST,
        _ => DETAILS_LEAST,
    };
    (room - AROUND_BODY).max(least)
}

fn scrolling(id: &str, body: AnyElement, most: f32) -> AnyElement {
    div()
        .id(SharedString::from(format!("claude-card-body-{id}")))
        .flex_none()
        .w_full()
        .min_w_0()
        .max_h(px(most))
        .overflow_y_scroll()
        .flex()
        .flex_col()
        .child(div().flex_none().w_full().min_w_0().child(body))
        .into_any_element()
}

/// Scrollable question body (answered steps, current prompt, options, preview) paired with a
/// pinned footer so short/scaled windows always keep the composer and action buttons reachable.
#[allow(clippy::too_many_arguments)]
fn render_questions_section(
    id: &str,
    questions: &[flux_agent::session::Question],
    card: &crate::model::cards::CardState,
    focused: bool,
    answers: Stateful<Div>,
    body_max_h: f32,
    ui: UiColors,
    cx: &mut Context<AgentChat>,
) -> AnyElement {
    let done = render_answered(id, questions, card, ui, cx);
    let scroll_id = SharedString::from(format!("claude-q-body-{id}-{}", card.step));
    let question_el = questions.get(card.step).map(|question| {
        let options = match question.multi_select {
            true => render_strip(id, question, card, focused, ui, cx),
            false => render_options(id, question, card, focused, ui, cx),
        };
        let footer = render_question_footer(id, questions, question, card, focused, ui, cx);
        let scroll_body = div()
            .id(scroll_id)
            .w_full()
            .min_w_0()
            .max_h(px(body_max_h))
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap(px(8.))
            .children(done)
            .child(render_question_text(question, ui))
            .child(options)
            .children(render_hints(id, question, card, ui));
        answers.child(scroll_body).child(footer)
    });
    div()
        .w_full()
        .min_w_0()
        .flex()
        .flex_col()
        .gap(px(8.))
        .children(question_el)
        .into_any_element()
}

/// The user's choice on a plugin's card: the plugin hears it.
fn choose(chat: &mut AgentChat, id: &str, choice: ConfirmChoice, cx: &mut Context<AgentChat>) {
    if !takes_picks(chat, id) {
        return;
    }
    let session = chat.session().clone();
    session.update(cx, |session, cx| session.choose_on_card(id, choice, cx));
}

/// A plugin's card (API 0.5): its icon, the title with a dim subtitle; the quote of what is
/// answered, the text; the plugin's buttons — confirm (↵), edit, reject (Esc) — and its hint.
#[allow(clippy::too_many_arguments)]
pub(in crate::ui::cards) fn render_plugin_card(
    id: &str,
    tool: &PluginTool,
    card: &Confirmation,
    keyboard: bool,
    focus: &FocusHandle,
    ui: UiColors,
    cx: &mut Context<AgentChat>,
) -> AnyElement {
    let mark = match &tool.icon {
        Some(path) => source_icon(&IconSource::Asset(path.clone()), ui.accent)
            .size(px(15.))
            .into_any_element(),
        None => icon(IconName::Plug, ui.accent)
            .size(px(15.))
            .into_any_element(),
    };
    let header = div()
        .flex()
        .items_center()
        .gap(px(8.))
        .min_w_0()
        .child(mark)
        .child(
            div()
                .min_w_0()
                .truncate()
                .font_weight(FontWeight::SEMIBOLD)
                .child(card.title.clone()),
        )
        .children(card.subtitle.clone().map(|subtitle| {
            div()
                .min_w_0()
                .truncate()
                .text_size(px(theme::TEXT_SM))
                .text_color(ui.text_muted)
                .child(subtitle)
        }));
    let quote = card
        .quote
        .clone()
        .map(|(author, text)| plugin_quote(id, author, text, ui));
    let text = div()
        .id(SharedString::from(format!("claude-plugin-card-text-{id}")))
        .w_full()
        .min_w_0()
        .max_h(px(PREVIEW_MAX_HEIGHT))
        .overflow_y_scroll()
        .flex()
        .flex_col()
        .px(px(12.))
        .py(px(8.))
        .rounded(px(ui::RADIUS_MD))
        .bg(ui.hover)
        .text_color(ui.foreground)
        .child(div().w_full().min_w_0().child(card.text.clone()));
    let buttons = plugin_buttons(id, card, keyboard, focus, ui, cx);
    let shown = SharedString::from(format!("claude-card-{id}"));
    let id = id.to_string();
    div()
        .id(shown)
        .flex_none()
        .w_full()
        .min_w_0()
        .flex()
        .flex_col()
        .gap(px(8.))
        .on_mouse_down(
            gpui::MouseButton::Left,
            cx.listener(move |chat, _, window, cx| {
                chat.cards.keyboard = Some(id.clone());
                if let Some(focus) = &chat.cards.focus {
                    window.focus(focus);
                }
                cx.notify();
            }),
        )
        .child(header)
        .children(quote)
        .child(text)
        .child(buttons)
        .into_any_element()
}

/// The message a plugin's card answers: its author and text.
fn plugin_quote(id: &str, author: String, text: String, ui: UiColors) -> impl IntoElement {
    div()
        .id(SharedString::from(format!("claude-plugin-card-quote-{id}")))
        .w_full()
        .min_w_0()
        .max_h(px(NOTE_MAX_HEIGHT))
        .overflow_y_scroll()
        .flex()
        .flex_col()
        .gap(px(2.))
        .pl(px(10.))
        .border_l_2()
        .border_color(ui.accent)
        .text_size(px(theme::TEXT_SM))
        .child(
            div()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(ui.accent_text)
                .child(author),
        )
        .child(
            div()
                .w_full()
                .min_w_0()
                .text_color(ui.text_muted)
                .child(text),
        )
}

/// The plugin's buttons; those of the card with the keyboard take ↵, ⌘↵ and Esc.
fn plugin_buttons(
    id: &str,
    card: &Confirmation,
    keyboard: bool,
    focus: &FocusHandle,
    ui: UiColors,
    cx: &mut Context<AgentChat>,
) -> Stateful<Div> {
    let button_id = |suffix: &str| SharedString::from(format!("claude-plugin-card-{suffix}-{id}"));
    let confirm_key = answer_key(0, true, false, cx);
    let reject_key = answer_key(0, false, true, cx);
    let on = |choice: ConfirmChoice| {
        let id = id.to_string();
        cx.listener(move |chat, event: &ClickEvent, _, cx| {
            if !activating(event) {
                choose(chat, &id, choice, cx)
            }
        })
    };
    let button = |suffix: &str, label: &str, look: AnswerLook| {
        answer_button(button_id(suffix), label.to_string(), look, ui)
    };
    let confirm = button("confirm", &card.confirm, AnswerLook::Recommended)
        .tooltip(ui::tooltip(card.confirm.clone(), confirm_key))
        .on_click(on(ConfirmChoice::Confirmed));
    let edit = card
        .edit
        .as_deref()
        .map(|label| button("edit", label, AnswerLook::Plain).on_click(on(ConfirmChoice::Edit)));
    let reject = button("reject", &card.reject, AnswerLook::Plain)
        .tooltip(ui::tooltip(card.reject.clone(), reject_key))
        .on_click(on(ConfirmChoice::Rejected));
    let row = answer_row()
        .child(confirm)
        .children(edit)
        .child(reject)
        .children(card.hint.clone().map(|hint| {
            // On a line of its own: beside the buttons, in a row that wraps, a sentence is as wide
            // as a letter.
            div()
                .w_full()
                .min_w_0()
                .text_size(px(theme::TEXT_SM))
                .text_color(ui.text_muted)
                .child(hint)
        }));
    let answer = |choice: ConfirmChoice| {
        move |chat: &mut AgentChat, cx: &mut Context<AgentChat>| {
            if let Some(id) = chat.cards.keyboard.clone() {
                choose(chat, &id, choice, cx);
            }
        }
    };
    let (take, take_too) = (
        answer(ConfirmChoice::Confirmed),
        answer(ConfirmChoice::Confirmed),
    );
    let refuse = answer(ConfirmChoice::Rejected);
    row.id(button_id("buttons")).when(keyboard, |row| {
        row.key_context(ROWS_CONTEXT)
            .track_focus(focus)
            .on_action(cx.listener(move |chat, _: &Confirm, _, cx| take(chat, cx)))
            .on_action(cx.listener(move |chat, _: &TakeRecommended, _, cx| take_too(chat, cx)))
            .on_action(cx.listener(move |chat, _: &Dismiss, _, cx| refuse(chat, cx)))
            .on_key_down(cx.listener(type_into_message))
    })
}
