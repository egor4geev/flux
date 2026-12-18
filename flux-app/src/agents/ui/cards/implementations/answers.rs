use std::time::Instant;

use flux_agent::Answer;
use flux_agent::session::{Pending, PendingKind, Question};
use gpui::prelude::*;
use gpui::{App, Context, Focusable, Window};

use crate::agents::chat::ClaudeChat;
use crate::agents::ui::cards::{Choice, rows, takes_picks};
use crate::base::input::TextInput;
use crate::i18n::{tr, trf};

/// What Claude is told when the user denies without saying what to do instead: the turn stops.
const DENY_AND_STOP: &str =
    "The user rejected this action. Stop and wait for the user to tell you how to proceed.";

const KEEP_PLANNING: &str = "The user doesn't approve the plan yet: keep planning.";

const DECLINED: &str = "The user declined to answer the questions.";

// --- Answers ---

/// Claude's questions as answered: the question's text → the chosen labels (", " between several)
/// and the "Other" text.
pub(crate) fn question_answers(
    questions: &[Question],
    chosen: &[Vec<usize>],
    other: &[String],
) -> Vec<(String, String)> {
    questions
        .iter()
        .enumerate()
        .map(|(index, question)| {
            let mut parts: Vec<String> = chosen
                .get(index)
                .into_iter()
                .flatten()
                .filter_map(|option| question.options.get(*option))
                .map(|option| option.label.clone())
                .collect();
            if let Some(text) = other
                .get(index)
                .map(|text| text.trim())
                .filter(|t| !t.is_empty())
            {
                parts.push(text.to_string());
            }
            (question.question.clone(), parts.join(", "))
        })
        .collect()
}

/// The deny answer for what the user wrote: their words go to Claude, which goes on; nothing
/// written — the turn stops, as Esc in the CLI.
pub(crate) fn deny(feedback: &str) -> Answer {
    let feedback = feedback.trim();
    if feedback.is_empty() {
        Answer::Deny {
            message: DENY_AND_STOP.to_string(),
            interrupt: true,
        }
    } else {
        Answer::Deny {
            message: format!("The user rejected this action and said: {feedback}"),
            interrupt: false,
        }
    }
}

pub(crate) fn keep_planning(feedback: &str) -> Answer {
    let feedback = feedback.trim();
    if feedback.is_empty() {
        Answer::KeepPlanning(KEEP_PLANNING.to_string())
    } else {
        Answer::KeepPlanning(format!("Keep planning. The user said: {feedback}"))
    }
}

/// Sends the answer of a card.
fn answer(chat: &mut ClaudeChat, id: &str, answer: Answer, cx: &mut Context<ClaudeChat>) {
    let session = chat.session().clone();
    let id = id.to_string();
    session.update(cx, |session, cx| session.answer(&id, answer, cx));
}

/// The pending question of a card, read fresh from the session.
pub(in crate::agents::ui::cards) fn pending_of(
    chat: &ClaudeChat,
    id: &str,
    cx: &App,
) -> Option<Pending> {
    chat.session().read(cx).model().pending(id).cloned()
}

/// What a row does when taken.
pub(in crate::agents::ui::cards) fn take_row(
    chat: &mut ClaudeChat,
    id: &str,
    index: usize,
    window: &mut Window,
    cx: &mut Context<ClaudeChat>,
) {
    if !takes_picks(chat, id) {
        return;
    }
    let Some(pending) = pending_of(chat, id, cx) else {
        return;
    };
    if let PendingKind::Questions(questions) = &pending.kind {
        return pick_option(chat, id, &pending, questions, index, window, cx);
    }
    let cwd = chat.session().read(cx).model().info.cwd.clone();
    let Some(row) = rows(&pending, &cwd).get(index).cloned() else {
        return;
    };
    if let Some(card) = chat.cards.cards.get_mut(id) {
        card.highlighted = index;
    }
    match row.choice {
        Choice::Allow { remember } => answer(chat, id, Answer::Allow { remember }, cx),
        Choice::Approve { accept_edits } => {
            answer(chat, id, Answer::ApprovePlan { accept_edits }, cx)
        }
        Choice::Deny | Choice::KeepPlanning => open_field(chat, id, window, cx),
    }
}

/// Opens (and focuses) the field for what Claude should do instead.
fn open_field(chat: &mut ClaudeChat, id: &str, window: &mut Window, cx: &mut Context<ClaudeChat>) {
    let plan = matches!(
        pending_of(chat, id, cx).map(|pending| pending.kind),
        Some(PendingKind::Plan { .. })
    );
    let agent_name = chat.session().read(cx).descriptor().name.clone();
    let Some(card) = chat.cards.cards.get_mut(id) else {
        return;
    };
    let field = card
        .field
        .get_or_insert_with(|| {
            let placeholder = if plan {
                tr("What should change in the plan?").to_string()
            } else {
                trf("Tell {0} what to do instead (optional)", &[&agent_name])
            };
            cx.new(|cx| TextInput::new(placeholder, cx))
        })
        .clone();
    window.focus(&field.focus_handle(cx));
    cx.notify();
}

/// ↵ in a card's text field.
pub(in crate::agents::ui::cards) fn submit_field(
    chat: &mut ClaudeChat,
    id: &str,
    window: &mut Window,
    cx: &mut Context<ClaudeChat>,
) {
    let Some(pending) = pending_of(chat, id, cx) else {
        return;
    };
    if let PendingKind::Questions(questions) = &pending.kind {
        return next_question(chat, id, &pending, questions, window, cx);
    }
    let text = chat
        .cards
        .cards
        .get(id)
        .and_then(|card| card.field.as_ref())
        .map(|field| field.read(cx).text())
        .unwrap_or_default();
    let reply = match pending.kind {
        PendingKind::Plan { .. } => keep_planning(&text),
        _ => deny(&text),
    };
    answer(chat, id, reply, cx);
}

/// Esc in a card's text field: the field closes, the rows get the keys.
pub(in crate::agents::ui::cards) fn close_field(
    chat: &mut ClaudeChat,
    id: &str,
    window: &mut Window,
    cx: &mut Context<ClaudeChat>,
) {
    let is_question = matches!(
        pending_of(chat, id, cx).map(|pending| pending.kind),
        Some(PendingKind::Questions(_))
    );
    if let Some(card) = chat.cards.cards.get_mut(id)
        && !is_question
    {
        card.field = None;
    }
    if let Some(focus) = &chat.cards.focus {
        window.focus(focus);
    }
    cx.notify();
}

/// Esc on the rows: deny and stop, decline the questions, keep planning.
pub(in crate::agents::ui::cards) fn dismiss(
    chat: &mut ClaudeChat,
    id: &str,
    cx: &mut Context<ClaudeChat>,
) {
    if !takes_picks(chat, id) {
        return;
    }
    let Some(pending) = pending_of(chat, id, cx) else {
        return;
    };
    let reply = match pending.kind {
        PendingKind::Plan { .. } => keep_planning(""),
        PendingKind::Questions(_) => Answer::Deny {
            message: DECLINED.to_string(),
            interrupt: true,
        },
        _ => deny(""),
    };
    answer(chat, id, reply, cx);
}

/// A number key or a click on an option of Claude's questions: one answer — taken and the next
/// question; several answers — toggled; "Other" — its field.
fn pick_option(
    chat: &mut ClaudeChat,
    id: &str,
    pending: &Pending,
    questions: &[Question],
    index: usize,
    window: &mut Window,
    cx: &mut Context<ClaudeChat>,
) {
    let Some(card) = chat.cards.cards.get_mut(id) else {
        return;
    };
    let step = card.step.min(questions.len().saturating_sub(1));
    let Some(question) = questions.get(step) else {
        return;
    };
    card.highlighted = index;
    if index == question.options.len() {
        // "Other": the field takes the keys.
        let field = card.other[step]
            .get_or_insert_with(|| cx.new(|cx| TextInput::new(tr("Your answer"), cx)))
            .clone();
        if !question.multi_select {
            card.chosen[step].clear();
        }
        window.focus(&field.focus_handle(cx));
        cx.notify();
        return;
    }
    if index > question.options.len() {
        return;
    }
    if question.multi_select {
        let chosen = &mut card.chosen[step];
        match chosen.iter().position(|option| *option == index) {
            Some(position) => {
                chosen.remove(position);
            }
            None => chosen.push(index),
        }
        cx.notify();
        return;
    }
    card.chosen[step] = vec![index];
    card.other[step] = None;
    next_question(chat, id, pending, questions, window, cx);
}

/// Next (or Submit on the last question): answered when every question has an answer.
pub(in crate::agents::ui::cards) fn next_question(
    chat: &mut ClaudeChat,
    id: &str,
    _pending: &Pending,
    questions: &[Question],
    window: &mut Window,
    cx: &mut Context<ClaudeChat>,
) {
    let Some(card) = chat.cards.cards.get_mut(id) else {
        return;
    };
    let other: Vec<String> = card
        .other
        .iter()
        .map(|field| {
            field
                .as_ref()
                .map(|field| field.read(cx).text())
                .unwrap_or_default()
        })
        .collect();
    let step = card.step;
    let answered = |step: usize| {
        card.chosen
            .get(step)
            .is_some_and(|chosen| !chosen.is_empty())
            || other.get(step).is_some_and(|text| !text.trim().is_empty())
    };
    if !answered(step) {
        return;
    }
    if step + 1 < questions.len() {
        card.step = step + 1;
        card.highlighted = 0;
        card.shown = Some(Instant::now());
        if let Some(focus) = &chat.cards.focus {
            window.focus(focus);
        }
        cx.notify();
        return;
    }
    let answers = question_answers(questions, &card.chosen, &other);
    answer(chat, id, Answer::Answers(answers), cx);
}

/// The number of rows the keys move through on a card.
fn row_count(chat: &ClaudeChat, pending: &Pending, cx: &App) -> usize {
    match &pending.kind {
        PendingKind::Questions(questions) => {
            let step = chat
                .cards
                .cards
                .get(&pending.id)
                .map_or(0, |card| card.step);
            questions
                .get(step.min(questions.len().saturating_sub(1)))
                .map_or(0, |question| question.options.len() + 1)
        }
        _ => rows(pending, &chat.session().read(cx).model().info.cwd).len(),
    }
}

pub(in crate::agents::ui::cards) fn move_highlight(
    chat: &mut ClaudeChat,
    step: isize,
    cx: &mut Context<ClaudeChat>,
) {
    let Some(id) = chat.cards.keyboard.clone() else {
        return;
    };
    let Some(pending) = pending_of(chat, &id, cx) else {
        return;
    };
    let count = row_count(chat, &pending, cx);
    if count == 0 {
        return;
    }
    if let Some(card) = chat.cards.cards.get_mut(&id) {
        card.highlighted = (card.highlighted as isize + step).rem_euclid(count as isize) as usize;
        cx.notify();
    }
}

/// ↵ on the rows: the highlighted row; on a question with several answers — Next / Submit.
pub(in crate::agents::ui::cards) fn confirm(
    chat: &mut ClaudeChat,
    window: &mut Window,
    cx: &mut Context<ClaudeChat>,
) {
    let Some(id) = chat.cards.keyboard.clone() else {
        return;
    };
    if !takes_picks(chat, &id) {
        return;
    }
    let Some(pending) = pending_of(chat, &id, cx) else {
        return;
    };
    let highlighted = chat.cards.cards.get(&id).map_or(0, |card| card.highlighted);
    if let PendingKind::Questions(questions) = &pending.kind {
        let step = chat.cards.cards.get(&id).map_or(0, |card| card.step);
        let multi = questions
            .get(step)
            .is_some_and(|question| question.multi_select);
        let has_choice = chat
            .cards
            .cards
            .get(&id)
            .and_then(|card| card.chosen.get(step))
            .is_some_and(|chosen| !chosen.is_empty());
        if multi && has_choice {
            return next_question(chat, &id, &pending, questions, window, cx);
        }
    }
    take_row(chat, &id, highlighted, window, cx);
}

#[cfg(test)]
mod tests {
    use super::*;
    use flux_agent::session::QuestionOption;

    #[test]
    fn answers_join_several_labels() {
        let option = |label: &str| QuestionOption {
            value: label.into(),
            label: label.into(),
            description: String::new(),
            preview: None,
        };
        let questions = vec![
            Question {
                question: "Color?".into(),
                header: "Color".into(),
                options: vec![option("Red"), option("Green")],
                multi_select: false,
            },
            Question {
                question: "Sizes?".into(),
                header: "Size".into(),
                options: vec![option("S"), option("M"), option("L")],
                multi_select: true,
            },
        ];
        let answers = question_answers(
            &questions,
            &[vec![1], vec![0, 2]],
            &[String::new(), "XL".into()],
        );
        assert_eq!(
            answers,
            vec![
                ("Color?".to_string(), "Green".to_string()),
                ("Sizes?".to_string(), "S, L, XL".to_string()),
            ]
        );
    }

    #[test]
    fn deny_without_words_stops_the_turn() {
        assert!(matches!(
            deny("  "),
            Answer::Deny {
                interrupt: true,
                ..
            }
        ));
        match deny("use cargo") {
            Answer::Deny { message, interrupt } => {
                assert!(!interrupt);
                assert!(message.ends_with("use cargo"));
            }
            other => panic!("{other:?}"),
        }
        assert!(matches!(keep_planning(""), Answer::KeepPlanning(text) if text == KEEP_PLANNING));
    }
}
