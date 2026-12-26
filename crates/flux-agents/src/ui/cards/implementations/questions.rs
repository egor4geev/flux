//! The agent's questions, one at a time: the answered ones above in a line each, the options as
//! buttons (a strip when several can be picked), what the options mean below.

use flux_agent::session::{PendingKind, Question};
use gpui::prelude::*;
use gpui::{AnyElement, ClickEvent, Context, Div, FontWeight, SharedString, Window, div, px};

use crate::chat::AgentChat;
use crate::model::cards::{CardState, activating, new_card, question_answers, recommended_options};
use crate::model::console::option_label;
use crate::ui::blocks::{
    AnswerLook, answer_button, answer_row, answer_strip, answer_with, question_answer,
};
use crate::ui::cards::{
    PREVIEW_MAX_HEIGHT, answer_key, answer_keys, change_answer, has_focus, next_question,
    pending_of, ringed, star, take_row, takes_picks, write_answer,
};
use flux_base::components as ui;
use flux_base::i18n::{tr, trf};
use flux_base::icons::{IconName, icon};
use flux_base::motion;
use flux_base::theme::{self, UiColors};

/// The questions already answered: the question, the answer, "Change".
pub(in crate::ui::cards) fn render_answered(
    id: &str,
    questions: &[Question],
    card: &CardState,
    ui: UiColors,
    cx: &mut Context<AgentChat>,
) -> Vec<AnyElement> {
    let answers = question_answers(questions, &card.chosen, &card.other);
    answers
        .into_iter()
        .take(card.step)
        .enumerate()
        .map(|(step, (question, answer))| {
            let id = id.to_string();
            let shown = question_answer(&question, &shown_answer(&answer), Vec::new(), ui);
            div()
                .flex()
                .items_baseline()
                .gap(px(8.))
                .text_size(px(theme::TEXT_MD))
                .text_color(ui.text_muted)
                .child(div().flex_1().min_w_0().child(shown))
                .child(
                    div()
                        .id(SharedString::from(format!("claude-q-change-{id}-{step}")))
                        .flex_none()
                        .text_size(px(theme::TEXT_SM))
                        .text_color(ui.accent_text)
                        .cursor_pointer()
                        .hover(|style| style.underline())
                        .active(motion::press)
                        .child(tr("Change"))
                        .on_click(cx.listener(move |chat, event: &ClickEvent, window, cx| {
                            if !activating(event) {
                                chat.cards.keyboard = Some(id.clone());
                                change_answer(chat, &id, step, window, cx);
                            }
                        })),
                )
                .into_any_element()
        })
        .collect()
}

/// The labels without the agent's "(Recommended)".
fn shown_answer(answer: &str) -> String {
    answer.replace(" (Recommended)", "")
}

/// The question on screen.
pub(in crate::ui::cards) fn render_question_text(question: &Question, ui: UiColors) -> Div {
    div()
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(ui.foreground)
        .child(question.question.clone())
}

/// The options of a question with one answer: buttons, the recommended one in accent.
pub(in crate::ui::cards) fn render_options(
    id: &str,
    question: &Question,
    card: &CardState,
    focused: bool,
    ui: UiColors,
    cx: &mut Context<AgentChat>,
) -> Div {
    let recommended = recommended_options(question).first().copied();
    let chosen = card.chosen.get(card.step).and_then(|chosen| chosen.first());
    let buttons: Vec<_> = question
        .options
        .iter()
        .enumerate()
        .map(|(index, option)| {
            let (label, _) = option_label(&option.label);
            let first = recommended == Some(index);
            let look = match first {
                true => AnswerLook::Recommended,
                false => AnswerLook::Plain,
            };
            let given = !first && chosen == Some(&index);
            let mark = first.then(|| star(ui).into_any_element()).or_else(|| {
                let check = icon(IconName::Check, ui.accent).size(px(13.));
                given.then(|| check.into_any_element())
            });
            let button_id = SharedString::from(format!("claude-q-{id}-{}-{index}", card.step));
            let ring = focused && card.highlighted == index && !first;
            let key = answer_key(index, first, false, cx);
            let id = id.to_string();
            ringed(
                answer_with(button_id, mark, label.to_string(), look, ui),
                ring,
                ui,
            )
            .tooltip(ui::tooltip(label.to_string(), key))
            .on_click(cx.listener(move |chat, event: &ClickEvent, window, cx| {
                if activating(event) {
                    return;
                }
                chat.cards.keyboard = Some(id.clone());
                take_row(chat, &id, index, window, cx);
            }))
        })
        .collect();
    let own = own_answer(id, question, card, focused, ui, cx);
    answer_row().children(buttons).child(own)
}

/// The options of a question with several answers: a strip of them, Submit (Next) below.
pub(in crate::ui::cards) fn render_strip(
    id: &str,
    questions: &[Question],
    question: &Question,
    card: &CardState,
    focused: bool,
    ui: UiColors,
    cx: &mut Context<AgentChat>,
) -> Div {
    let recommended = recommended_options(question);
    let chosen = card.chosen.get(card.step).cloned().unwrap_or_default();
    let options: Vec<_> = question
        .options
        .iter()
        .enumerate()
        .map(|(index, option)| {
            let cell = SharedString::from(format!("claude-q-{id}-{}-{index}", card.step));
            (
                cell.into(),
                SharedString::from(option_label(&option.label).0.to_string()),
                chosen.contains(&index),
                recommended.contains(&index),
            )
        })
        .collect();
    let strip = answer_strip(options, ui, |index, cell| {
        let id = id.to_string();
        let on = focused && card.highlighted == index;
        cell.when(on, |cell| cell.underline()).on_click(cx.listener(
            move |chat, event: &ClickEvent, window, cx| {
                if activating(event) {
                    return;
                }
                chat.cards.keyboard = Some(id.clone());
                take_row(chat, &id, index, window, cx);
            },
        ))
    });
    let last = card.step == card.reached && card.step + 1 >= questions.len();
    let label = match last {
        true => tr("Submit"),
        false => tr("Next"),
    };
    let send = {
        let button_id = SharedString::from(format!("claude-q-next-{id}"));
        let ready = card.answered(card.step);
        let id = id.to_string();
        answer_button(button_id, label, AnswerLook::Recommended, ui)
            .when(!ready, |button| button.opacity(0.5))
            .tooltip(ui::tooltip(label, answer_key(0, true, false, cx)))
            .on_click(cx.listener(move |chat, event: &ClickEvent, window, cx| {
                if activating(event) || !takes_picks(chat, &id) {
                    return;
                }
                let Some(pending) = pending_of(chat, &id, cx) else {
                    return;
                };
                if let PendingKind::Questions(questions) = &pending.kind {
                    next_question(chat, &id, questions, window, cx);
                }
            }))
    };
    let picked = trf(
        "{0} of {1} picked",
        &[&chosen.len(), &question.options.len()],
    );
    let own = own_answer(id, question, card, focused, ui, cx);
    div()
        .w_full()
        .min_w_0()
        .flex()
        .flex_col()
        .gap(px(8.))
        .child(strip)
        .child(
            answer_row().child(send).child(own).child(
                div()
                    .text_size(px(theme::TEXT_SM))
                    .text_color(ui.text_muted)
                    .child(picked),
            ),
        )
}

/// "Your answer…": the message field takes it.
fn own_answer(
    id: &str,
    question: &Question,
    card: &CardState,
    focused: bool,
    ui: UiColors,
    cx: &mut Context<AgentChat>,
) -> gpui::Stateful<Div> {
    let index = question.options.len();
    let button_id = SharedString::from(format!("claude-q-{id}-{}-own", card.step));
    let id = id.to_string();
    let button = answer_button(button_id, tr("Your answer…"), AnswerLook::Quiet, ui);
    ringed(button, focused && card.highlighted == index, ui)
        .tooltip(ui::tooltip(
            tr("Write the answer in the message field"),
            answer_key(index, false, false, cx),
        ))
        .on_click(cx.listener(move |chat, event: &ClickEvent, window, cx| {
            if !activating(event) {
                write_answer(chat, &id, window, cx);
            }
        }))
}

/// What the options mean, a line each; the recommended one says so. Then the preview of the
/// option the keys are on.
pub(in crate::ui::cards) fn render_hints(
    id: &str,
    question: &Question,
    card: &CardState,
    ui: UiColors,
) -> Div {
    let recommended = recommended_options(question);
    let lines = question.options.iter().enumerate();
    let lines = lines.filter_map(|(index, option)| {
        let (label, _) = option_label(&option.label);
        let text = match (recommended.contains(&index), option.description.trim()) {
            (true, "") => trf("Recommended: “{0}”", &[&label]),
            (true, text) => trf("Recommended: “{0}” — {1}", &[&label, &text]),
            (false, "") => return None,
            (false, text) => trf("“{0}” — {1}", &[&label, &text]),
        };
        Some(div().w_full().min_w_0().child(text))
    });
    let preview = question
        .options
        .get(card.highlighted)
        .and_then(|option| option.preview.clone());
    div()
        .w_full()
        .min_w_0()
        .flex()
        .flex_col()
        .gap(px(3.))
        .text_size(px(theme::TEXT_SM))
        .text_color(ui.text_muted)
        .children(lines)
        .children(preview.map(|preview| {
            div()
                .id(SharedString::from(format!("claude-q-preview-{id}")))
                .mt(px(4.))
                .max_h(px(PREVIEW_MAX_HEIGHT))
                .overflow_y_scroll()
                .px(px(10.))
                .py(px(6.))
                .rounded(px(ui::RADIUS_SM))
                .bg(ui.hover)
                .text_color(ui.foreground)
                .font_family(theme::code_font())
                .whitespace_nowrap()
                .children(
                    preview
                        .lines()
                        .map(|line| div().child(line.to_string()))
                        .collect::<Vec<_>>(),
                )
        }))
}

/// Current question step index for `pending_id` in `cards` (shared with the progress strip).
pub(crate) fn question_step(cards: &crate::ui::cards::CardsState, id: &str) -> usize {
    cards.cards.get(id).map_or(0, |card| card.step)
}

/// The strip's part that takes the keys of its question `id`, as the rows of a card do.
pub(crate) fn strip_keys(
    chat: &AgentChat,
    id: &str,
    cx: &mut Context<AgentChat>,
) -> gpui::Stateful<Div> {
    let keyboard = chat.cards.keyboard.as_deref() == Some(id);
    match chat.cards.focus.clone() {
        Some(focus) => answer_keys(id, keyboard, &focus, cx),
        None => div().id("claude-progress-keys"),
    }
}

/// The answer of the strip's question `id` the keys are on, while it has them.
pub(crate) fn strip_highlight(chat: &AgentChat, id: &str, window: &Window) -> Option<usize> {
    let keys = chat.cards.keyboard.as_deref() == Some(id) && has_focus(&chat.cards, window);
    let card = chat.cards.cards.get(id).filter(|_| keys)?;
    Some(card.highlighted)
}

/// Answers an option of a session-backed `Pending` request from the progress strip via the shared
/// `cards` state machine (so answering in the strip or card closes both without duplicate replies).
pub(crate) fn answer_pending_option(
    chat: &mut AgentChat,
    id: &str,
    index: usize,
    window: &mut Window,
    cx: &mut Context<AgentChat>,
) {
    let Some(pending) = pending_of(chat, id, cx) else {
        return;
    };
    chat.cards
        .cards
        .entry(id.to_string())
        .or_insert_with(|| new_card(&pending));
    chat.cards.keyboard = Some(id.to_string());
    take_row(chat, id, index, window, cx);
}

/// Focuses the composer in reply mode ("Your answer…") for a question shown in the progress strip.
pub(crate) fn write_pending_answer(
    chat: &mut AgentChat,
    id: &str,
    window: &mut Window,
    cx: &mut Context<AgentChat>,
) {
    if let Some(pending) = pending_of(chat, id, cx) {
        chat.cards
            .cards
            .entry(id.to_string())
            .or_insert_with(|| new_card(&pending));
        write_answer(chat, id, window, cx);
    }
}
