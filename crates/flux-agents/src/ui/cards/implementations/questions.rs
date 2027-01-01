//! The agent's questions, one at a time: answered ones above in a line each, wrapping full-width
//! option cards with clear recommendation and multi-select states, and a dedicated footer row for
//! Submit / "Your answer…".

use flux_agent::session::{PendingKind, Question, QuestionOption};
use gpui::prelude::*;
use gpui::{
    AnyElement, ClickEvent, Context, Div, FontWeight, SharedString, Stateful, Window, div, px,
};

use crate::chat::AgentChat;
use crate::model::cards::{CardState, activating, new_card, question_answers, recommended_options};
use crate::model::console::Press;
use crate::model::console::{option_label, strip_recommended_markers};
use crate::ui::blocks::{AnswerLook, answer_button, answer_row, question_answer};
use crate::ui::cards::{
    PREVIEW_MAX_HEIGHT, answer_key, answer_keys, change_answer, has_focus, next_question,
    pending_of, ringed, take_row, takes_picks, write_answer,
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
            let shown = question_answer(
                &question,
                &strip_recommended_markers(&answer),
                Vec::new(),
                ui,
            );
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

/// The question on screen, wrapping cleanly across lines.
pub(in crate::ui::cards) fn render_question_text(question: &Question, ui: UiColors) -> Div {
    div()
        .w_full()
        .min_w_0()
        .text_size(px(theme::TEXT_MD))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(ui.foreground)
        .child(question.question.clone())
}

/// The options of a single-select question: wrapping cards in a vertical stack, genuine
/// recommendations highlighted with a localized badge.
pub(in crate::ui::cards) fn render_options(
    id: &str,
    question: &Question,
    card: &CardState,
    focused: bool,
    ui: UiColors,
    cx: &mut Context<AgentChat>,
) -> Div {
    let recommended = recommended_options(question);
    let chosen = card.chosen.get(card.step).and_then(|chosen| chosen.first());
    let rows: Vec<_> = question
        .options
        .iter()
        .enumerate()
        .map(|(index, option)| {
            let is_rec = recommended.contains(&index);
            let is_chosen = chosen == Some(&index);
            let ring = focused && card.highlighted == index;
            let button_id = SharedString::from(format!("claude-q-{id}-{}-{index}", card.step));
            let key = answer_key(
                index,
                is_rec && recommended.first() == Some(&index),
                false,
                cx,
            );
            let id = id.to_string();
            let row = single_option_card(button_id, index, option, is_rec, is_chosen, ui);
            ringed(row, ring, ui)
                .when_some(key, |el, key| {
                    el.tooltip(ui::tooltip(
                        option_label(&option.label).0.to_string(),
                        Some(key),
                    ))
                })
                .on_click(cx.listener(move |chat, event: &ClickEvent, window, cx| {
                    if activating(event) {
                        return;
                    }
                    chat.cards.keyboard = Some(id.clone());
                    take_row(chat, &id, index, Press::Click, window, cx);
                }))
        })
        .collect();
    div()
        .w_full()
        .min_w_0()
        .flex()
        .flex_col()
        .gap(px(6.))
        .children(rows)
}

/// The options of a multi-select question: wrapping option rows with clear checkboxes, visually
/// distinguishing checked items from recommended ones without pre-selecting for the user.
pub(in crate::ui::cards) fn render_strip(
    id: &str,
    question: &Question,
    card: &CardState,
    focused: bool,
    ui: UiColors,
    cx: &mut Context<AgentChat>,
) -> Div {
    let recommended = recommended_options(question);
    let chosen = card.chosen.get(card.step).cloned().unwrap_or_default();
    let rows: Vec<_> = question
        .options
        .iter()
        .enumerate()
        .map(|(index, option)| {
            let is_rec = recommended.contains(&index);
            let picked = chosen.contains(&index);
            let ring = focused && card.highlighted == index;
            let row_id = SharedString::from(format!("claude-q-{id}-{}-{index}", card.step));
            let key = answer_key(index, false, false, cx);
            let id = id.to_string();
            let row = multi_option_card(row_id, option, picked, is_rec, ui);
            ringed(row, ring, ui)
                .when_some(key, |el, key| {
                    el.tooltip(ui::tooltip(
                        option_label(&option.label).0.to_string(),
                        Some(key),
                    ))
                })
                .on_click(cx.listener(move |chat, event: &ClickEvent, window, cx| {
                    if activating(event) {
                        return;
                    }
                    chat.cards.keyboard = Some(id.clone());
                    take_row(chat, &id, index, Press::Click, window, cx);
                }))
        })
        .collect();
    div()
        .w_full()
        .min_w_0()
        .flex()
        .flex_col()
        .gap(px(6.))
        .children(rows)
}

/// Dedicated footer pinned below the scrollable options list so Submit / Next, "Your answer…",
/// and the selection counter remain visible and reachable even in short windows.
pub(in crate::ui::cards) fn render_question_footer(
    id: &str,
    questions: &[Question],
    question: &Question,
    card: &CardState,
    focused: bool,
    ui: UiColors,
    cx: &mut Context<AgentChat>,
) -> Div {
    let own = own_answer(id, question, card, focused, ui, cx);
    if !question.multi_select {
        return div().w_full().min_w_0().flex().items_center().child(own);
    }
    let chosen_len = card.chosen.get(card.step).map_or(0, Vec::len);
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
            .when(!ready, |button| button.opacity(0.45))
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
    let picked_label = trf("{0} of {1} picked", &[&chosen_len, &question.options.len()]);
    answer_row().child(send).child(own).child(
        div()
            .text_size(px(theme::TEXT_SM))
            .text_color(ui.text_muted)
            .child(picked_label),
    )
}

fn single_option_card(
    id: SharedString,
    index: usize,
    option: &QuestionOption,
    recommended: bool,
    chosen: bool,
    ui: UiColors,
) -> Stateful<Div> {
    let (label, _) = option_label(&option.label);
    let dark = ui.editor.l < 0.5;
    let (bg, border, hovered) = if recommended {
        let bg = ui
            .editor
            .blend(UiColors::tint(ui.accent, if dark { 0.16 } else { 0.10 }));
        let border = UiColors::tint(ui.accent, if dark { 0.52 } else { 0.48 });
        let hovered = ui
            .editor
            .blend(UiColors::tint(ui.accent, if dark { 0.24 } else { 0.16 }));
        (bg, border, hovered)
    } else if chosen {
        let bg = ui.editor.blend(UiColors::tint(ui.accent, 0.08));
        (bg, UiColors::tint(ui.accent, 0.36), bg.blend(ui.hover))
    } else {
        (ui.editor, ui.divider, ui.editor.blend(ui.hover))
    };
    let leading = if chosen {
        div()
            .flex_none()
            .w(px(18.))
            .h(px(18.))
            .mt(px(1.))
            .flex()
            .items_center()
            .justify_center()
            .child(icon(IconName::Check, ui.accent_text).size(px(14.)))
    } else if recommended {
        div()
            .flex_none()
            .w(px(18.))
            .h(px(18.))
            .mt(px(1.))
            .flex()
            .items_center()
            .justify_center()
            .child(icon(IconName::Star, ui.accent_text).size(px(14.)))
    } else {
        div()
            .flex_none()
            .w(px(18.))
            .h(px(18.))
            .mt(px(1.))
            .rounded(px(5.))
            .bg(UiColors::tint(ui.foreground, 0.07))
            .flex()
            .items_center()
            .justify_center()
            .text_size(px(theme::TEXT_XS))
            .font_weight(FontWeight::MEDIUM)
            .text_color(ui.text_muted)
            .child((index + 1).to_string())
    };
    option_card_frame(id, bg, border, hovered)
        .child(leading)
        .child(option_card_body(
            label,
            &option.description,
            recommended,
            false,
            ui,
        ))
}

fn multi_option_card(
    id: SharedString,
    option: &QuestionOption,
    picked: bool,
    recommended: bool,
    ui: UiColors,
) -> Stateful<Div> {
    let (label, _) = option_label(&option.label);
    let dark = ui.editor.l < 0.5;
    let (bg, border, hovered) = if picked {
        let bg = ui
            .editor
            .blend(UiColors::tint(ui.accent, if dark { 0.22 } else { 0.14 }));
        let hovered = ui
            .editor
            .blend(UiColors::tint(ui.accent, if dark { 0.28 } else { 0.19 }));
        (bg, ui.accent, hovered)
    } else if recommended {
        let bg = ui
            .editor
            .blend(UiColors::tint(ui.amber, if dark { 0.12 } else { 0.09 }));
        let border = UiColors::tint(ui.amber, if dark { 0.42 } else { 0.44 });
        let hovered = ui
            .editor
            .blend(UiColors::tint(ui.amber, if dark { 0.18 } else { 0.14 }));
        (bg, border, hovered)
    } else {
        (ui.editor, ui.divider, ui.editor.blend(ui.hover))
    };
    let checkbox = div()
        .flex_none()
        .size(px(16.))
        .mt(px(2.))
        .rounded(px(4.))
        .border_1()
        .flex()
        .items_center()
        .justify_center()
        .when(picked, |box_| {
            box_.bg(ui.accent)
                .border_color(ui.accent)
                .child(icon(IconName::Check, ui.accent_label()).size(px(12.)))
        })
        .when(!picked, |box_| {
            box_.bg(ui.editor).border_color(if recommended {
                UiColors::tint(ui.amber, 0.55)
            } else {
                ui.input_border
            })
        });
    option_card_frame(id, bg, border, hovered)
        .child(checkbox)
        .child(option_card_body(
            label,
            &option.description,
            recommended,
            picked,
            ui,
        ))
}

fn option_card_frame(
    id: SharedString,
    bg: gpui::Hsla,
    border: gpui::Hsla,
    hovered: gpui::Hsla,
) -> Stateful<Div> {
    div()
        .id(id)
        .w_full()
        .min_w_0()
        .px(px(12.))
        .py(px(9.))
        .flex()
        .items_start()
        .gap(px(10.))
        .rounded(px(ui::RADIUS_MD))
        .border_1()
        .border_color(border)
        .bg(bg)
        .cursor_pointer()
        .hover(move |style| style.bg(hovered))
}

fn option_card_body(
    label: &str,
    description: &str,
    recommended: bool,
    emphasized: bool,
    ui: UiColors,
) -> Div {
    let desc = description.trim();
    let badge = recommended.then(|| {
        div()
            .w_full()
            .min_w_0()
            .flex()
            .items_center()
            .child(recommended_badge(emphasized, ui))
    });
    div()
        .flex_1()
        .min_w_0()
        .flex()
        .flex_col()
        .gap(px(3.))
        .children(badge)
        .child(
            div()
                .w_full()
                .min_w_0()
                .text_size(px(theme::TEXT_MD))
                .font_weight(if emphasized || recommended {
                    FontWeight::SEMIBOLD
                } else {
                    FontWeight::MEDIUM
                })
                .text_color(ui.foreground)
                .child(label.to_string()),
        )
        .when(!desc.is_empty(), |col| {
            col.child(
                div()
                    .w_full()
                    .min_w_0()
                    .text_size(px(theme::TEXT_SM))
                    .text_color(ui.text_muted)
                    .child(desc.to_string()),
            )
        })
}

/// Readable localized badge marking an explicitly recommended option without showing raw English
/// `(Recommended)` text.
pub(crate) fn recommended_badge(on_accent_card: bool, ui: UiColors) -> Div {
    let (bg, color) = if on_accent_card {
        (UiColors::tint(ui.accent, 0.22), ui.accent_text)
    } else {
        (ui.accent_soft, ui.accent_text)
    };
    div()
        .flex_none()
        .mt(px(1.))
        .h(px(20.))
        .px(px(7.))
        .rounded(px(10.))
        .bg(bg)
        .flex()
        .items_center()
        .gap(px(4.))
        .text_size(px(theme::TEXT_XS))
        .font_weight(FontWeight::MEDIUM)
        .text_color(color)
        .child(icon(IconName::Star, color).size(px(11.)))
        .child(tr("Recommended"))
}

/// "Your answer…": the message field takes it.
fn own_answer(
    id: &str,
    question: &Question,
    card: &CardState,
    focused: bool,
    ui: UiColors,
    cx: &mut Context<AgentChat>,
) -> Stateful<Div> {
    let index = question.options.len();
    let button_id = SharedString::from(format!("claude-q-{id}-{}-own", card.step));
    let id = id.to_string();
    let button = div()
        .id(button_id)
        .min_h(px(30.))
        .px(px(10.))
        .py(px(5.))
        .flex()
        .items_center()
        .gap(px(6.))
        .rounded(px(ui::RADIUS_MD))
        .border_1()
        .border_color(ui.divider)
        .bg(ui.editor)
        .text_size(px(theme::TEXT_SM))
        .font_weight(FontWeight::MEDIUM)
        .text_color(ui.text_soft)
        .cursor_pointer()
        .hover(move |style| style.bg(ui.hover).text_color(ui.foreground))
        .active(motion::press)
        .child(icon(IconName::Pencil, ui.text_muted).size(px(13.)))
        .child(tr("Your answer…"));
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

/// Preview code block for the option the keys are on, when the agent supplies one. Option
/// descriptions and recommendation markers live directly inside each option card above.
pub(in crate::ui::cards) fn render_hints(
    id: &str,
    question: &Question,
    card: &CardState,
    ui: UiColors,
) -> Option<Stateful<Div>> {
    let preview = question
        .options
        .get(card.highlighted)
        .and_then(|option| option.preview.clone())?;
    Some(
        div()
            .id(SharedString::from(format!("claude-q-preview-{id}")))
            .w_full()
            .min_w_0()
            .max_h(px(PREVIEW_MAX_HEIGHT))
            .overflow_y_scroll()
            .px(px(10.))
            .py(px(6.))
            .rounded(px(ui::RADIUS_SM))
            .bg(ui.hover)
            .text_size(px(theme::TEXT_SM))
            .text_color(ui.foreground)
            .font_family(theme::code_font())
            .whitespace_nowrap()
            .children(
                preview
                    .lines()
                    .map(|line| div().child(line.to_string()))
                    .collect::<Vec<_>>(),
            ),
    )
}

/// Current question step index for `pending_id` in `cards` (shared with the progress strip).
pub(crate) fn question_step(cards: &crate::ui::cards::CardsState, id: &str) -> usize {
    cards.cards.get(id).map_or(0, |card| card.step)
}

/// The strip's part that takes the keys of its question `id`, as the rows of a card do.
pub(crate) fn strip_keys(chat: &AgentChat, id: &str, cx: &mut Context<AgentChat>) -> Stateful<Div> {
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
    take_row(chat, id, index, Press::Key, window, cx);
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
