use std::time::Instant;

use flux_agent::session::{Pending, PendingKind, Question};
use gpui::prelude::*;
use gpui::{
    AnyElement, ClickEvent, Context, Entity, FontWeight, HighlightStyle, SharedString, StyledText,
    div, px,
};

use crate::agents::chat::ClaudeChat;
use crate::agents::model::cards::{CardState, Choice, Row, activating};
use crate::agents::ui::cards::{
    CloseField, FIELD_CONTEXT, PREVIEW_MAX_HEIGHT, SubmitField, close_field, next_question,
    pending_of, submit_field, take_row, takes_picks,
};
use crate::base::components as ui;
use crate::base::input::TextInput;
use crate::base::theme::{self, UiColors};
use crate::i18n::{tr, trf};

/// The rows of a permission, edit or plan card: a number, the label (`code` in the code style),
/// its key on the right.
pub(in crate::agents::ui::cards) fn render_rows(
    id: &str,
    rows: &[Row],
    highlighted: usize,
    keyboard: bool,
    ui: UiColors,
    cx: &mut Context<ClaudeChat>,
) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .gap(px(2.))
        .children(rows.iter().enumerate().map(|(index, row)| {
            let id = id.to_string();
            let selected = keyboard && index == highlighted;
            let primary = index == 0 && !matches!(row.choice, Choice::Deny);
            option_row(
                SharedString::from(format!("claude-row-{id}-{index}")),
                index,
                selected,
                ui,
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .when(primary, |label| label.font_weight(FontWeight::MEDIUM))
                    .child(code_label(&row.label, ui)),
            )
            .children(row.hint.filter(|_| keyboard).map(|hint| ui::keys(hint, ui)))
            .on_click(cx.listener(move |chat, event: &ClickEvent, window, cx| {
                if activating(event) {
                    return;
                }
                chat.cards.keyboard = Some(id.clone());
                take_row(chat, &id, index, window, cx);
            }))
            .into_any_element()
        }))
        .into_any_element()
}

/// A row of options: its number, highlighted when the keys are on it.
fn option_row(
    id: SharedString,
    index: usize,
    selected: bool,
    ui: UiColors,
) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .flex()
        .items_center()
        .gap(px(8.))
        .min_h(px(28.))
        .px(px(8.))
        .py(px(3.))
        .rounded(px(ui::RADIUS_SM))
        .cursor_pointer()
        .when(selected, |row| row.bg(ui.list_selected))
        .when(!selected, move |row| {
            row.hover(move |style| style.bg(ui.hover))
        })
        .child(
            div()
                .flex_none()
                .w(px(14.))
                .text_size(px(theme::TEXT_SM))
                .text_color(if selected { ui.accent_text } else { ui.dim })
                .child(if index < 9 {
                    (index + 1).to_string()
                } else {
                    String::new()
                }),
        )
}

/// A label with the parts in backticks styled as code.
fn code_label(label: &str, ui: UiColors) -> StyledText {
    let mut text = String::new();
    let mut highlights = Vec::new();
    for (index, part) in label.split('`').enumerate() {
        let start = text.len();
        text.push_str(part);
        if index % 2 == 1 && !part.is_empty() {
            highlights.push((
                start..text.len(),
                HighlightStyle {
                    color: Some(ui.accent_text),
                    background_color: Some(UiColors::tint(ui.accent, 0.12)),
                    ..Default::default()
                },
            ));
        }
    }
    StyledText::new(text).with_highlights(highlights)
}

/// The question on screen: its chip and its text.
pub(in crate::agents::ui::cards) fn render_question_text(
    questions: &[Question],
    step: usize,
    ui: UiColors,
) -> AnyElement {
    let Some(question) = questions.get(step.min(questions.len().saturating_sub(1))) else {
        return div().into_any_element();
    };
    div()
        .flex()
        .items_start()
        .gap(px(8.))
        .when(!question.header.is_empty(), |row| {
            row.child(ui::badge(question.header.clone(), ui.accent_text))
        })
        .child(
            div()
                .flex_1()
                .min_w_0()
                .font_weight(FontWeight::MEDIUM)
                .child(question.question.clone()),
        )
        .when(question.multi_select, |row| {
            row.child(
                div()
                    .flex_none()
                    .text_size(px(theme::TEXT_SM))
                    .text_color(ui.dim)
                    .child(tr("Several answers")),
            )
        })
        .into_any_element()
}

/// The options of the question on screen, "Other" last; the highlighted option's preview below.
pub(in crate::agents::ui::cards) fn render_question_options(
    id: &str,
    questions: &[Question],
    card: &CardState,
    ui: UiColors,
    cx: &mut Context<ClaudeChat>,
) -> AnyElement {
    let step = card.step.min(questions.len().saturating_sub(1));
    let Some(question) = questions.get(step) else {
        return div().into_any_element();
    };
    let chosen = card.chosen.get(step).cloned().unwrap_or_default();
    let other_open = card.other.get(step).is_some_and(Option::is_some);
    let mut rows: Vec<AnyElement> = question
        .options
        .iter()
        .enumerate()
        .map(|(index, option)| {
            let on = chosen.contains(&index);
            let mark = if question.multi_select {
                ui::checkbox(
                    SharedString::from(format!("claude-q-check-{id}-{step}-{index}")),
                    ui::CheckState::from_bool(on),
                    ui,
                )
                .into_any_element()
            } else {
                ui::radio(
                    SharedString::from(format!("claude-q-radio-{id}-{step}-{index}")),
                    on,
                    ui,
                )
                .into_any_element()
            };
            let id = id.to_string();
            option_row(
                SharedString::from(format!("claude-q-{id}-{step}-{index}")),
                index,
                index == card.highlighted,
                ui,
            )
            .child(mark)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(option.label.clone())
                    .when(!option.description.is_empty(), |text| {
                        text.child(
                            // A flex column too (see `render_card`): measured as a block, the
                            // description was laid out a letter wide.
                            div()
                                .flex()
                                .flex_col()
                                .text_size(px(theme::TEXT_SM))
                                .text_color(ui.text_muted)
                                .child(option.description.clone()),
                        )
                    }),
            )
            .on_click(cx.listener(move |chat, event: &ClickEvent, window, cx| {
                if activating(event) {
                    return;
                }
                chat.cards.keyboard = Some(id.clone());
                take_row(chat, &id, index, window, cx);
            }))
            .into_any_element()
        })
        .collect();
    let other_index = question.options.len();
    let other_id = id.to_string();
    rows.push(
        option_row(
            SharedString::from(format!("claude-q-{id}-{step}-other")),
            other_index,
            card.highlighted == other_index,
            ui,
        )
        .child(if question.multi_select {
            ui::checkbox(
                SharedString::from(format!("claude-q-check-{id}-{step}-other")),
                ui::CheckState::from_bool(other_open),
                ui,
            )
            .into_any_element()
        } else {
            ui::radio(
                SharedString::from(format!("claude-q-radio-{id}-{step}-other")),
                other_open && chosen.is_empty(),
                ui,
            )
            .into_any_element()
        })
        .child(div().flex_1().text_color(ui.text_muted).child(tr("Other…")))
        .on_click(cx.listener(move |chat, event: &ClickEvent, window, cx| {
            if activating(event) {
                return;
            }
            chat.cards.keyboard = Some(other_id.clone());
            take_row(chat, &other_id, other_index, window, cx);
        }))
        .into_any_element(),
    );
    let preview = question
        .options
        .get(card.highlighted)
        .and_then(|option| option.preview.clone());
    div()
        .flex()
        .flex_col()
        .gap(px(2.))
        .children(rows)
        .children(preview.map(|preview| {
            div()
                .id(SharedString::from(format!("claude-q-preview-{id}")))
                .mt(px(6.))
                .max_h(px(PREVIEW_MAX_HEIGHT))
                .overflow_y_scroll()
                .px(px(8.))
                .py(px(6.))
                .rounded(px(ui::RADIUS_SM))
                .bg(ui.input_background)
                .border_1()
                .border_color(ui.input_border)
                .font_family(theme::code_font())
                .text_size(px(theme::TEXT_SM))
                .whitespace_nowrap()
                .children(
                    preview
                        .lines()
                        .map(|line| div().child(line.to_string()))
                        .collect::<Vec<_>>(),
                )
        }))
        .into_any_element()
}

/// Back / Next / Submit of Claude's questions.
pub(in crate::agents::ui::cards) fn render_question_footer(
    id: &str,
    questions: &[Question],
    card: &CardState,
    ui: UiColors,
    cx: &mut Context<ClaudeChat>,
) -> AnyElement {
    let step = card.step.min(questions.len().saturating_sub(1));
    let last = step + 1 >= questions.len();
    let answered = card
        .chosen
        .get(step)
        .is_some_and(|chosen| !chosen.is_empty())
        || card.other.get(step).is_some_and(Option::is_some);
    let label = if last { tr("Submit") } else { tr("Next") };
    let (next_id, back_id) = (id.to_string(), id.to_string());
    div()
        .flex()
        .items_center()
        .gap(px(8.))
        .when(questions.len() > 1, |row| {
            row.child(
                div()
                    .text_size(px(theme::TEXT_SM))
                    .text_color(ui.dim)
                    .child(trf("{0} of {1}", &[&(step + 1), &questions.len()])),
            )
        })
        .child(div().flex_1())
        .when(step > 0, |row| {
            row.child(
                ui::text_button(
                    SharedString::from(format!("claude-q-back-{id}")),
                    tr("Back"),
                    false,
                    ui,
                )
                .on_click(cx.listener(
                    move |chat, event: &ClickEvent, window, cx| {
                        if activating(event) {
                            return;
                        }
                        if let Some(card) = chat.cards.cards.get_mut(&back_id) {
                            card.step = card.step.saturating_sub(1);
                            card.highlighted = 0;
                            card.shown = Some(Instant::now());
                        }
                        if let Some(focus) = &chat.cards.focus {
                            window.focus(focus);
                        }
                        cx.notify();
                    },
                )),
            )
        })
        .child(
            ui::primary_button(
                SharedString::from(format!("claude-q-next-{id}")),
                label,
                answered,
                ui,
            )
            .on_click(cx.listener(move |chat, event: &ClickEvent, window, cx| {
                if activating(event) || !takes_picks(chat, &next_id) {
                    return;
                }
                let Some(pending) = pending_of(chat, &next_id, cx) else {
                    return;
                };
                if let PendingKind::Questions(questions) = &pending.kind {
                    next_question(chat, &next_id, &pending, questions, window, cx);
                }
            })),
        )
        .into_any_element()
}

/// The field of a card: what to do instead (deny, reject), the plan's feedback, an "Other" answer.
pub(in crate::agents::ui::cards) fn render_field(
    id: &str,
    pending: &Pending,
    card: &CardState,
    ui: UiColors,
    cx: &mut Context<ClaudeChat>,
) -> Option<AnyElement> {
    // The button: a refusal in the error color; keeping on planning isn't one.
    let (field, button, danger): (Entity<TextInput>, Option<SharedString>, bool) = match &pending
        .kind
    {
        PendingKind::Questions(_) => {
            let step = card.step;
            (card.other.get(step)?.clone()?, None, false)
        }
        PendingKind::Plan { .. } => (card.field.clone()?, Some(tr("Keep Planning").into()), false),
        PendingKind::Edit(_) => (card.field.clone()?, Some(tr("Reject").into()), true),
        PendingKind::Tool => (card.field.clone()?, Some(tr("Deny").into()), true),
    };
    let submit_id = id.to_string();
    let (enter_id, escape_id) = (id.to_string(), id.to_string());
    Some(
        div()
            .key_context(FIELD_CONTEXT)
            .on_action(cx.listener(move |chat, _: &SubmitField, window, cx| {
                submit_field(chat, &enter_id, window, cx)
            }))
            .on_action(cx.listener(move |chat, _: &CloseField, window, cx| {
                close_field(chat, &escape_id, window, cx)
            }))
            .flex()
            .items_center()
            .gap(px(8.))
            .child(div().flex_1().min_w_0().child(field))
            .children(button.map(|label| {
                ui::text_button(
                    SharedString::from(format!("claude-field-submit-{submit_id}")),
                    label,
                    danger,
                    ui,
                )
                .on_click(cx.listener(
                    move |chat, event: &ClickEvent, window, cx| {
                        if !activating(event) {
                            submit_field(chat, &submit_id, window, cx)
                        }
                    },
                ))
            }))
            .into_any_element(),
    )
}
