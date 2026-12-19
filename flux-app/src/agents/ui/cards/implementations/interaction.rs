use std::collections::HashSet;
use std::sync::Arc;
use std::time::Instant;

use flux_agent::Session;
use flux_agent::session::PendingKind;
use gpui::prelude::*;
use gpui::{AnyElement, Context, Entity, Focusable, KeyDownEvent, Window, div, px};

use crate::agents::chat::ClaudeChat;
use crate::agents::model::cards::{highlighted_blocks, new_card, settled, typed_text};
use crate::agents::session::ClaudeSession;
use crate::agents::ui::cards::{
    CardsState, render_background, render_card, render_plugin_card, render_tasks,
};
use crate::base::theme::Theme;
use crate::base::{components as ui, markdown};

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

/// Whether a card has the keyboard (the chat's Esc and ↵ shouldn't act then).
pub fn has_focus(state: &CardsState, window: &Window) -> bool {
    state
        .focus
        .as_ref()
        .is_some_and(|focus| focus.is_focused(window))
}

/// The pending questions and the task list; `None` when there is nothing.
pub fn render(
    state: &mut CardsState,
    session: &Entity<ClaudeSession>,
    model: &Session,
    window: &mut Window,
    cx: &mut Context<ClaudeChat>,
) -> Option<AnyElement> {
    let ui = Theme::ui(cx);
    let focus = state.focus.get_or_insert_with(|| cx.focus_handle()).clone();
    sync(state, model, window, cx);

    let cards: Vec<AnyElement> = model
        .pending
        .iter()
        .map(|pending| {
            let keyboard = state.keyboard.as_deref() == Some(pending.id.as_str());
            let plugin_card = session
                .read(cx)
                .plugin_tools()
                .card(&pending.id)
                .map(|(tool, card)| (tool.clone(), card.clone()));
            match plugin_card {
                Some((tool, card)) => {
                    render_plugin_card(&pending.id, &tool, &card, keyboard, &focus, ui, window, cx)
                }
                None => render_card(
                    state, session, pending, model, keyboard, &focus, ui, window, cx,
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
            .gap(px(ui::GAP))
            .pb(px(ui::GAP))
            .children(cards)
            .children(tasks)
            .children(background)
            .into_any_element(),
    )
}

/// Keeps the per-card state in step with the session: new questions get state (and the keyboard,
/// when the cards already had it or nothing has focus), answered ones lose it.
fn sync(
    state: &mut CardsState,
    model: &Session,
    window: &mut Window,
    cx: &mut Context<ClaudeChat>,
) {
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
        let cards_had_keys = has_focus(state, window)
            || state
                .keyboard
                .as_ref()
                .and_then(|id| state.cards.get(id))
                .and_then(|card| card.field.as_ref())
                .is_some_and(|field| field.focus_handle(cx).is_focused(window));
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
pub(in crate::agents::ui::cards) fn takes_picks(chat: &ClaudeChat, id: &str) -> bool {
    chat.cards
        .cards
        .get(id)
        .is_none_or(|card| settled(card.shown, Instant::now()))
}

/// A key no binding of the rows took — a letter, a sign, in any layout: the user is writing a
/// message, so the message field takes the keys, this one first.
pub(in crate::agents::ui::cards) fn type_into_message(
    chat: &mut ClaudeChat,
    event: &KeyDownEvent,
    window: &mut Window,
    cx: &mut Context<ClaudeChat>,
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
fn highlight_plan(id: String, plan: String, cx: &mut Context<ClaudeChat>) {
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
