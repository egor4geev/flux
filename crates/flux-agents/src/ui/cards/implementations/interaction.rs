use std::collections::HashSet;
use std::sync::Arc;
use std::time::Instant;

use flux_agent::Session;
use flux_agent::session::{Pending, PendingKind};
use gpui::prelude::*;
use gpui::{AnyElement, App, Context, Entity, KeyDownEvent, Window, div, px};

use crate::chat::AgentChat;
use crate::model::cards::{
    folded, highlighted_blocks, new_card, request_title_for, run_title, settled, tool_details,
    typed_text,
};
use crate::session::AgentSession;
use crate::ui::cards::{
    CardsState, FoldedCard, question_mark, render_background, render_card, render_folded,
    render_plugin_card, render_tasks, room_beside,
};
use flux_base::icons::IconName;
use flux_base::markdown;
use flux_base::theme::{Theme, UiColors};

/// Focus to the newest card, if there is one: the chat calls it when a question arrives and the
/// message field is empty (a field the user is typing in keeps the keyboard).
pub fn take_focus(state: &mut CardsState, model: &Session, window: &mut Window) {
    let Some(newest) = model.pending.last() else {
        return;
    };
    state.keyboard = Some(newest.id.clone());
    if let Some(focus) = &state.focus {
        window.focus(focus);
    }
}

/// Opens the question `request`, which the user has come to answer. `keys` — the card takes them,
/// also in a chat that hasn't been drawn yet.
pub(crate) fn show_question(
    state: &mut CardsState,
    model: &Session,
    request: &str,
    keys: bool,
    window: &mut Window,
    cx: &App,
) {
    let Some(pending) = model.pending(request) else {
        return;
    };
    // What waits in a chat opened for this one hasn't just arrived: it doesn't take its place.
    state.seen = model.pending.iter().map(|asked| asked.id.clone()).collect();
    state.keyboard = Some(request.to_string());
    let card = state.cards.entry(request.to_string());
    card.or_insert_with(|| new_card(pending)).shown = Some(Instant::now());
    if keys {
        let focus = state.focus.get_or_insert_with(|| cx.focus_handle());
        window.focus(focus);
    }
}

/// Whether a card has the keyboard (the chat's Esc and ↵ shouldn't act then).
pub fn has_focus(state: &CardsState, window: &Window) -> bool {
    state
        .focus
        .as_ref()
        .is_some_and(|focus| focus.is_focused(window))
}

/// The pending questions and the task list; `None` when there is nothing. The question `in_strip`
/// is drawn by the progress strip, with its state and keys kept here as any other's.
pub fn render(
    state: &mut CardsState,
    session: &Entity<AgentSession>,
    model: &Session,
    in_strip: Option<&str>,
    window: &mut Window,
    cx: &mut Context<AgentChat>,
) -> Option<AnyElement> {
    let ui = Theme::ui(cx);
    let focus = state.focus.get_or_insert_with(|| cx.focus_handle()).clone();
    sync(state, model, window, cx);
    // Only what this frame draws is in sight.
    state.sight.take();
    state.tight = false;

    // Two whole cards, one of them about a run, wouldn't leave the buttons and the message field in
    // sight: the one with the keys is whole, the others are a line each.
    let folded = folded_cards(state, session.read(cx), in_strip, ui);
    state.all_folded &= folded.len() > 1;
    let height = state.chat_height(window);
    let beside = room_beside(folded.len(), height, state.all_folded);
    state.crowded = !folded.is_empty() && !beside.1;
    let room = (!folded.is_empty()).then_some(beside.0);
    let others = render_folded(state, &folded, height, ui, cx);
    let cards: Vec<AnyElement> = model
        .pending
        .iter()
        .filter(|pending| in_strip != Some(pending.id.as_str()))
        .filter(|pending| folded.iter().all(|folded| folded.id != pending.id))
        .map(|pending| {
            let keyboard = state.keyboard.as_deref() == Some(pending.id.as_str());
            let plugin_card = session
                .read(cx)
                .plugin_tools()
                .card(&pending.id)
                .map(|(tool, card)| (tool.clone(), card.clone()));
            match plugin_card {
                Some((tool, card)) => {
                    render_plugin_card(&pending.id, &tool, &card, keyboard, &focus, ui, cx)
                }
                None => render_card(
                    state,
                    session,
                    pending,
                    model,
                    folded.len(),
                    room,
                    keyboard,
                    &focus,
                    ui,
                    window,
                    cx,
                ),
            }
        })
        .collect();
    let tasks = render_tasks(state, model, ui, window, cx);
    let background = render_background(session, model, ui, cx);
    if cards.is_empty() && tasks.is_none() && background.is_none() {
        return None;
    }
    Some(
        div()
            .flex_none()
            .w_full()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(px(if state.tight { 8. } else { 16. }))
            .pb(px(if state.tight { 6. } else { 14. }))
            .children(others)
            .children(cards)
            .children(tasks)
            .children(background)
            .into_any_element(),
    )
}

/// The questions but the one with the keys, while one about a run is among them.
fn folded_cards(
    state: &CardsState,
    session: &AgentSession,
    in_strip: Option<&str>,
    ui: UiColors,
) -> Vec<FoldedCard> {
    let pending = &session.model().pending;
    let asked = pending
        .iter()
        .filter(|asked| in_strip != Some(asked.id.as_str()));
    let asked = asked.map(|asked| (asked.id.as_str(), session.approval(&asked.id).is_some()));
    let others = folded(&asked.collect::<Vec<_>>(), state.keyboard.as_deref());
    let others = pending
        .iter()
        .filter(|asked| others.contains(&asked.id.as_str()));
    others
        .map(|asked| folded_card(asked, session, ui))
        .collect()
}

/// A question in a line: what asks, in the words of its card, and what about.
fn folded_card(asked: &Pending, session: &AgentSession, ui: UiColors) -> FoldedCard {
    let id = asked.id.clone();
    if let Some(approval) = session.approval(&id) {
        let (glyph, title) = run_title(&approval.tool).unwrap_or((IconName::Shield, ""));
        return FoldedCard {
            id,
            glyph,
            color: ui.warning,
            title: title.into(),
            detail: approval.code.clone(),
            code: true,
        };
    }
    if let Some((_, card)) = session.plugin_tools().card(&id) {
        return FoldedCard {
            id,
            glyph: IconName::Plug,
            color: ui.accent,
            title: card.title.to_string(),
            detail: card.text.to_string(),
            code: false,
        };
    }
    let (glyph, color) = question_mark(&asked.kind, ui);
    let detail = match &asked.kind {
        PendingKind::Tool => tool_details(asked, &session.model().info.cwd).0,
        PendingKind::Questions(questions) => questions.first().map(|it| it.question.clone()),
        PendingKind::Edit(_) | PendingKind::Plan { .. } => None,
    };
    FoldedCard {
        id,
        glyph,
        color,
        title: request_title_for(asked, &session.descriptor().name),
        detail: detail.unwrap_or_default(),
        code: matches!(asked.kind, PendingKind::Tool),
    }
}

/// Keeps the per-card state in step with the session: new questions get state (and the keyboard,
/// when the cards already had it or nothing has focus), answered ones lose it.
fn sync(state: &mut CardsState, model: &Session, window: &mut Window, cx: &mut Context<AgentChat>) {
    let ids: HashSet<String> = model
        .pending
        .iter()
        .map(|pending| pending.id.clone())
        .collect();
    state.cards.retain(|id, _| ids.contains(id));
    state.plans.retain(|id, _| ids.contains(id));
    let mut arrived = None;
    for pending in &model.pending {
        if !state.seen.contains(&pending.id) {
            arrived = Some(pending.id.clone());
        }
        if !state.cards.contains_key(&pending.id) {
            let card = new_card(pending);
            state.cards.insert(pending.id.clone(), card);
        }
        if let PendingKind::Plan { plan, .. } = &pending.kind
            && !state.plans.contains_key(&pending.id)
        {
            state
                .plans
                .insert(pending.id.clone(), Arc::new(markdown::parse(plan)));
            highlight_plan(pending.id.clone(), plan.clone(), cx);
        }
    }
    let keyboard_gone = state.keyboard.as_ref().is_none_or(|id| !ids.contains(id));
    if let Some(id) = arrived {
        let cards_had_keys = has_focus(state, window);
        state.keyboard = Some(id);
        if cards_had_keys || window.focused(cx).is_none() {
            take_focus(state, model, window);
        }
    } else if keyboard_gone {
        // The card with the keys was answered: the newest one left takes them (the chat gives the
        // message field the focus back when nothing is left: `has_focus`).
        state.keyboard = model.pending.last().map(|pending| pending.id.clone());
        if let Some(card) = state
            .keyboard
            .as_ref()
            .and_then(|id| state.cards.get_mut(id))
        {
            card.shown = Some(Instant::now());
        }
    }
    state.seen = ids;
}

/// Whether the card `id` takes picks now.
pub(in crate::ui::cards) fn takes_picks(chat: &AgentChat, id: &str) -> bool {
    chat.cards
        .cards
        .get(id)
        .is_none_or(|card| settled(card.shown, Instant::now()))
}

/// A key no binding of the rows took — a letter, a sign, in any layout: the user is writing a
/// message, so the message field takes the keys, this one first.
pub(in crate::ui::cards) fn type_into_message(
    chat: &mut AgentChat,
    event: &KeyDownEvent,
    window: &mut Window,
    cx: &mut Context<AgentChat>,
) {
    let Some(text) = typed_text(&event.keystroke).map(str::to_string) else {
        return;
    };
    chat.composer()
        .clone()
        .update(cx, |composer, cx| composer.type_text(&text, window, cx));
    cx.stop_propagation();
    cx.notify();
}

/// Parses the plan's code blocks' colors off the UI thread.
fn highlight_plan(id: String, plan: String, cx: &mut Context<AgentChat>) {
    let scopes = markdown::scopes(cx);
    cx.spawn(async move |chat, cx| {
        let blocks = cx
            .background_executor()
            .spawn(async move { highlighted_blocks(plan, scopes) })
            .await;
        chat.update(cx, |chat, cx| {
            if let Some(plan) = chat.cards.plans.get_mut(&id) {
                *plan = Arc::new(blocks);
                cx.notify();
            }
        })
        .ok();
    })
    .detach();
}
