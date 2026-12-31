use std::time::Instant;

use flux_agent::Answer;
use flux_agent::session::{Pending, PendingKind, Question};
use gpui::{App, Context, Window};

use crate::chat::AgentChat;
use crate::model::cards::{
    Choice, DECLINED, Row, decision, deny, first_highlight, keep_planning, key_takes,
    question_answers, recommended_options, recommended_row, rows,
};
use crate::model::console::Press;
use crate::ui::cards::takes_picks;

/// Sends the answer of a card; the conversation keeps what was decided.
pub(in crate::ui::cards) fn send_answer(
    chat: &mut AgentChat,
    id: &str,
    answer: Answer,
    cx: &mut Context<AgentChat>,
) {
    let session = chat.session().clone();
    if let Some(pending) = pending_of(chat, id, cx)
        && let Some(decision) = {
            let cwd = &session.read(cx).model().info.cwd;
            decision(&pending, &answer, cwd)
        }
    {
        let decisions = &mut chat.transcript.decisions;
        decisions.insert(pending.tool_use_id.clone(), decision);
    }
    let id = id.to_string();
    session.update(cx, |session, cx| session.answer(&id, answer, cx));
}

/// The pending question of a card, read fresh from the session.
pub(in crate::ui::cards) fn pending_of(chat: &AgentChat, id: &str, cx: &App) -> Option<Pending> {
    chat.session().read(cx).model().pending(id).cloned()
}

/// The buttons of a permission, an edit or a plan in sight now.
fn visible_rows(chat: &AgentChat, pending: &Pending, cx: &App) -> Vec<Row> {
    let more = chat
        .cards
        .cards
        .get(&pending.id)
        .is_some_and(|card| card.more);
    let mut rows = rows(pending, &chat.session().read(cx).model().info.cwd);
    rows.retain(|row| more || !row.rare);
    rows
}

/// Whether a key may take this answer: a run isn't let go by one while its warning or its answers
/// are out of sight.
fn key_may(chat: &AgentChat, id: &str, choice: &Choice, cx: &App) -> bool {
    if chat.session().read(cx).approval(id).is_none() {
        return true;
    }
    let sight = chat.cards.sight.borrow();
    let sight = sight.as_ref().filter(|(drawn, _)| drawn == id);
    key_takes(choice, sight.map(|(_, sight)| *sight))
}

/// What a button or an option does when taken.
pub(in crate::ui::cards) fn take_row(
    chat: &mut AgentChat,
    id: &str,
    index: usize,
    press: Press,
    window: &mut Window,
    cx: &mut Context<AgentChat>,
) {
    if !takes_picks(chat, id) {
        return;
    }
    let Some(pending) = pending_of(chat, id, cx) else {
        return;
    };
    if let PendingKind::Questions(questions) = &pending.kind {
        return pick_option(chat, id, questions, index, window, cx);
    }
    let Some(row) = visible_rows(chat, &pending, cx).get(index).cloned() else {
        return;
    };
    if press == Press::Key && !key_may(chat, id, &row.choice, cx) {
        return;
    }
    match row.choice {
        Choice::Allow { remember } => send_answer(chat, id, Answer::Allow { remember }, cx),
        Choice::Approve { accept_edits } => {
            send_answer(chat, id, Answer::ApprovePlan { accept_edits }, cx)
        }
        Choice::Deny => send_answer(chat, id, deny(""), cx),
        Choice::KeepPlanning => write_answer(chat, id, window, cx),
    }
}

/// "Your answer…", "Change the plan…": the message field takes the keys and says what it answers.
pub(in crate::ui::cards) fn write_answer(
    chat: &mut AgentChat,
    id: &str,
    window: &mut Window,
    cx: &mut Context<AgentChat>,
) {
    chat.cards.keyboard = Some(id.to_string());
    chat.cards.asked = Some(id.to_string());
    chat.focus_composer(window, cx);
    cx.notify();
}

/// Esc on the buttons: deny and stop, decline the questions, keep planning.
pub(in crate::ui::cards) fn dismiss(chat: &mut AgentChat, id: &str, cx: &mut Context<AgentChat>) {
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
    send_answer(chat, id, reply, cx);
}

/// A number key or a click on an option of Claude's questions: one answer — taken, and the next
/// question; several answers — toggled; past the options — an answer in the user's words.
fn pick_option(
    chat: &mut AgentChat,
    id: &str,
    questions: &[Question],
    index: usize,
    window: &mut Window,
    cx: &mut Context<AgentChat>,
) {
    let Some(card) = chat.cards.cards.get_mut(id) else {
        return;
    };
    let Some(question) = questions.get(card.step) else {
        return;
    };
    if index >= question.options.len() {
        if index == question.options.len() {
            write_answer(chat, id, window, cx);
        }
        return;
    }
    card.highlighted = index;
    card.pick(index, question.multi_select);
    if !question.multi_select {
        return next_question(chat, id, questions, window, cx);
    }
    cx.notify();
}

/// Next (Submit on the last question): the answers go when every question has one.
pub(in crate::ui::cards) fn next_question(
    chat: &mut AgentChat,
    id: &str,
    questions: &[Question],
    window: &mut Window,
    cx: &mut Context<AgentChat>,
) {
    let Some(card) = chat.cards.cards.get_mut(id) else {
        return;
    };
    if !card.answered(card.step) {
        return;
    }
    if card.go_on(questions.len()) {
        return start_question(chat, id, window, cx);
    }
    let answers = question_answers(questions, &card.chosen, &card.other);
    send_answer(chat, id, Answer::Answers(answers), cx);
}

/// "Change" at an answered question: it is on screen again.
pub(in crate::ui::cards) fn change_answer(
    chat: &mut AgentChat,
    id: &str,
    step: usize,
    window: &mut Window,
    cx: &mut Context<AgentChat>,
) {
    if let Some(card) = chat.cards.cards.get_mut(id) {
        card.show(step);
    }
    start_question(chat, id, window, cx);
}

/// The question that has just come on screen gets the keys, on the answer given before or the
/// recommended one.
fn start_question(
    chat: &mut AgentChat,
    id: &str,
    window: &mut Window,
    cx: &mut Context<AgentChat>,
) {
    let Some(pending) = pending_of(chat, id, cx) else {
        return;
    };
    if let Some(card) = chat.cards.cards.get_mut(id) {
        let given = card.chosen.get(card.step).and_then(|chosen| chosen.first());
        card.highlighted = given
            .copied()
            .unwrap_or_else(|| first_highlight(&pending, &[], card.step));
        card.shown = Some(Instant::now());
    }
    chat.cards.asked = None;
    if let Some(focus) = &chat.cards.focus {
        window.focus(focus);
    }
    cx.notify();
}

/// A message as the user's own answer to the question on screen; the next one comes, or the answers
/// go.
pub(in crate::ui::cards) fn reply_to_question(
    chat: &mut AgentChat,
    id: &str,
    questions: &[Question],
    text: &str,
    window: &mut Window,
    cx: &mut Context<AgentChat>,
) {
    let Some(card) = chat.cards.cards.get_mut(id) else {
        return;
    };
    let step = card.step;
    let (Some(chosen), Some(other)) = (card.chosen.get_mut(step), card.other.get_mut(step)) else {
        return;
    };
    chosen.clear();
    *other = text.to_string();
    next_question(chat, id, questions, window, cx);
}

pub(in crate::ui::cards) fn move_highlight(
    chat: &mut AgentChat,
    step: isize,
    cx: &mut Context<AgentChat>,
) {
    let Some(id) = chat.cards.keyboard.clone() else {
        return;
    };
    let Some(pending) = pending_of(chat, &id, cx) else {
        return;
    };
    let shown = chat.cards.cards.get(&id).map_or(0, |card| card.step);
    let count = match &pending.kind {
        // The user's own answer comes after the options.
        PendingKind::Questions(questions) => questions
            .get(shown)
            .map_or(0, |question| question.options.len() + 1),
        _ => visible_rows(chat, &pending, cx).len(),
    };
    if count == 0 {
        return;
    }
    if let Some(card) = chat.cards.cards.get_mut(&id) {
        card.highlighted = (card.highlighted as isize + step).rem_euclid(count as isize) as usize;
        cx.notify();
    }
}

/// ↵ on the buttons: the highlighted one; on a question with several answers — Next / Submit.
pub(in crate::ui::cards) fn confirm(
    chat: &mut AgentChat,
    window: &mut Window,
    cx: &mut Context<AgentChat>,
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
    let Some(card) = chat.cards.cards.get(&id) else {
        return;
    };
    let (highlighted, step) = (card.highlighted, card.step);
    if let PendingKind::Questions(questions) = &pending.kind
        && let Some(question) = questions.get(step)
        && question.multi_select
        && highlighted < question.options.len()
        && card.answered(step)
    {
        return next_question(chat, &id, questions, window, cx);
    }
    take_row(chat, &id, highlighted, Press::Key, window, cx);
}

/// ⌘↵, on the card or in the empty message field: the recommended answer, or the picked ones of
/// several. With nothing recommended — nothing, unless the keys are `on_card`: the answer they
/// are on.
pub(in crate::ui::cards) fn take_recommended(
    chat: &mut AgentChat,
    on_card: bool,
    window: &mut Window,
    cx: &mut Context<AgentChat>,
) {
    let Some(id) = chat.cards.keyboard.clone() else {
        return;
    };
    let Some(pending) = pending_of(chat, &id, cx) else {
        return;
    };
    let PendingKind::Questions(questions) = &pending.kind else {
        let index = recommended_row(&pending, &visible_rows(chat, &pending, cx));
        return take_row(chat, &id, index, Press::Key, window, cx);
    };
    let step = chat.cards.cards.get(&id).map_or(0, |card| card.step);
    let Some(question) = questions.get(step) else {
        return;
    };
    if question.multi_select {
        if takes_picks(chat, &id) {
            next_question(chat, &id, questions, window, cx);
        }
    } else if let Some(option) = recommended_options(question).first() {
        take_row(chat, &id, *option, Press::Key, window, cx);
    } else if on_card {
        confirm(chat, window, cx);
    }
}
