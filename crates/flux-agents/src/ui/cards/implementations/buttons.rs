//! The answer buttons of a permission, an edit and a plan, and the keys of the card that has them.

use flux_agent::session::Pending;
use gpui::prelude::*;
use gpui::{App, ClickEvent, Context, Div, FocusHandle, SharedString, Stateful, div, px};

use crate::chat::AgentChat;
use crate::model::cards::{CardState, Choice, Row, activating, recommended_row, space_toggles};
use crate::ui::blocks::{AnswerLook, answer_button, answer_row};
use crate::ui::cards::{
    Confirm, Dismiss, PickRow, ROWS_CONTEXT, SelectNext, SelectPrevious, TakeRecommended, Toggle,
    confirm, dismiss, move_highlight, pending_of, take_recommended, take_row, type_into_message,
};
use flux_base::components as ui;
use flux_base::i18n::tr;
use flux_base::icons::{IconName, icon};
use flux_base::theme::UiColors;

/// The part of a card the keys go to while it has them: the arrows, the numbers, ↵, ⌘↵ and Esc.
pub(in crate::ui::cards) fn answer_keys(
    id: &str,
    keyboard: bool,
    focus: &FocusHandle,
    cx: &mut Context<AgentChat>,
) -> Stateful<Div> {
    // A flex column, not a block: taffy lays a block's children out while measuring it, at the
    // width of their content, and a cached layout of the block then keeps them so — a long
    // question drew its options a word wide.
    let keys = div()
        .id(SharedString::from(format!("claude-card-rows-{id}")))
        .w_full()
        .min_w_0()
        .flex()
        .flex_col()
        .gap(px(8.));
    if !keyboard {
        return keys;
    }
    keys.key_context(ROWS_CONTEXT)
        .track_focus(focus)
        .on_action(cx.listener(|chat, _: &SelectPrevious, _, cx| move_highlight(chat, -1, cx)))
        .on_action(cx.listener(|chat, _: &SelectNext, _, cx| move_highlight(chat, 1, cx)))
        .on_action(cx.listener(|chat, _: &Confirm, window, cx| confirm(chat, window, cx)))
        .on_action(cx.listener(|chat, _: &TakeRecommended, window, cx| {
            take_recommended(chat, true, window, cx)
        }))
        .on_action(cx.listener(|chat, _: &Toggle, window, cx| {
            let Some(id) = chat.cards.keyboard.clone() else {
                return;
            };
            let Some(card) = chat.cards.cards.get(&id) else {
                return;
            };
            let (highlighted, step) = (card.highlighted, card.step);
            if pending_of(chat, &id, cx).is_some_and(|p| space_toggles(&p, step)) {
                take_row(chat, &id, highlighted, window, cx);
            }
        }))
        .on_action(cx.listener(|chat, action: &PickRow, window, cx| {
            if let Some(id) = chat.cards.keyboard.clone() {
                take_row(chat, &id, action.0, window, cx);
            }
        }))
        .on_action(cx.listener(|chat, _: &Dismiss, _, cx| {
            if let Some(id) = chat.cards.keyboard.clone() {
                dismiss(chat, &id, cx);
            }
        }))
        .on_key_down(cx.listener(type_into_message))
}

/// The answer the keys are on, once they left the recommended one: a ring around it.
pub(in crate::ui::cards) fn ringed(button: Stateful<Div>, on: bool, ui: UiColors) -> Stateful<Div> {
    button.when(on, |button| button.shadow(ui::focus_ring_at(ui, 1., false)))
}

/// The keys that take the answer `index`, for its tooltip: "⌘↵", "Esc", its number.
pub(in crate::ui::cards) fn answer_key(
    index: usize,
    recommended: bool,
    declines: bool,
    cx: &App,
) -> Option<SharedString> {
    if recommended {
        return ui::shortcut_for(&TakeRecommended, cx);
    }
    if declines {
        return ui::shortcut_for(&Dismiss, cx);
    }
    (index < 9).then(|| (index + 1).to_string().into())
}

/// The buttons of a permission, an edit or a plan; "…" shows the rare answers.
pub(in crate::ui::cards) fn render_buttons(
    pending: &Pending,
    rows: &[Row],
    card: &CardState,
    focused: bool,
    ui: UiColors,
    cx: &mut Context<AgentChat>,
) -> Div {
    let id = pending.id.as_str();
    let recommended = recommended_row(pending, rows);
    let visible = rows.iter().filter(|row| card.more || !row.rare);
    let buttons: Vec<_> = visible
        .enumerate()
        .map(|(index, row)| {
            let look = match (&row.choice, index == recommended) {
                (_, true) => AnswerLook::Recommended,
                (Choice::KeepPlanning, _) => AnswerLook::Quiet,
                _ => AnswerLook::Plain,
            };
            let button_id = SharedString::from(format!("claude-row-{id}-{index}"));
            let declines = row.choice == Choice::Deny;
            let key = answer_key(index, index == recommended, declines, cx);
            let ring = focused && index == card.highlighted && index != recommended;
            let id = id.to_string();
            ringed(
                answer_button(button_id, row.label.clone(), look, ui),
                ring,
                ui,
            )
            .tooltip(ui::tooltip(row.label.clone(), key))
            .on_click(cx.listener(move |chat, event: &ClickEvent, window, cx| {
                if activating(event) {
                    return;
                }
                chat.cards.keyboard = Some(id.clone());
                take_row(chat, &id, index, window, cx);
            }))
        })
        .collect();
    let hidden = !card.more && rows.iter().any(|row| row.rare);
    let more = hidden.then(|| {
        let more_id = SharedString::from(format!("claude-row-more-{id}"));
        let id = id.to_string();
        ui::icon_button(more_id, IconName::More, ui)
            .tooltip(ui::tooltip(tr("More answers"), None))
            .on_click(cx.listener(move |chat, event: &ClickEvent, _, cx| {
                if let Some(card) = chat.cards.cards.get_mut(&id)
                    && !activating(event)
                {
                    card.more = true;
                    cx.notify();
                }
            }))
    });
    answer_row().children(buttons).children(more)
}

/// A star before the recommended option.
pub(in crate::ui::cards) fn star(ui: UiColors) -> impl IntoElement {
    icon(IconName::Star, ui.accent_label()).size(px(13.))
}
