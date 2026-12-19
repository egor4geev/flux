use flux_agent::Session;
use flux_agent::session::{Pending, PendingKind};
use flux_plugin::api::tools::{ConfirmChoice, Confirmation};
use gpui::prelude::*;
use gpui::{
    AnyElement, ClickEvent, Context, Entity, FocusHandle, Focusable, FontWeight, SharedString,
    Window, div, px,
};

use crate::agents::chat::ClaudeChat;
use crate::agents::model::cards::{activating, rows, space_toggles};
use crate::agents::session::ClaudeSession;
use crate::agents::ui::cards::{
    CardsState, Confirm, Dismiss, NOTE_MAX_HEIGHT, PickRow, SelectNext, SelectPrevious, Toggle,
    confirm, dismiss, move_highlight, pending_of, render_edit_preview, render_field, render_header,
    render_plan, render_question_footer, render_question_options, render_question_text,
    render_rows, render_tool_details, take_row, takes_picks, type_into_message,
};
use crate::base::components as ui;
use crate::base::icons::{IconName, IconSource, icon, source_icon};
use crate::base::theme::{self, UiColors};
use crate::i18n::tr;
use crate::plugins::tools::PluginTool;

/// The rows of the card with the keyboard.
pub(in crate::agents::ui::cards) const ROWS_CONTEXT: &str = "ClaudeCardRows";

pub(in crate::agents::ui::cards) const PREVIEW_MAX_HEIGHT: f32 = 180.;

// --- Drawing ---

#[allow(clippy::too_many_arguments)]
pub(in crate::agents::ui::cards) fn render_card(
    state: &mut CardsState,
    session: &Entity<ClaudeSession>,
    pending: &Pending,
    model: &Session,
    keyboard: bool,
    focus: &FocusHandle,
    ui: UiColors,
    window: &mut Window,
    cx: &mut Context<ClaudeChat>,
) -> AnyElement {
    let cwd = model.info.cwd.clone();
    let id = pending.id.clone();
    let agent_name = session.read(cx).descriptor().name.clone();
    let header = render_header(pending, &agent_name, &cwd, ui, cx);
    let body: Option<AnyElement> = match &pending.kind {
        PendingKind::Tool => render_tool_details(pending, &cwd, ui),
        PendingKind::Edit(proposal) => Some(render_edit_preview(proposal, ui)),
        PendingKind::Plan { .. } => state
            .plans
            .get(&pending.id)
            .map(|blocks| render_plan(&pending.id, blocks, ui, cx)),
        PendingKind::Questions(questions) => {
            let card = state.cards.entry(pending.id.clone()).or_default();
            Some(render_question_text(questions, card.step, ui))
        }
    };
    let card = state.cards.entry(pending.id.clone()).or_default();
    let rows_element = match &pending.kind {
        PendingKind::Questions(questions) => render_question_options(&id, questions, card, ui, cx),
        _ => render_rows(
            &id,
            &rows(pending, &cwd),
            card.highlighted,
            keyboard,
            ui,
            cx,
        ),
    };
    // The rows of the card with the keyboard take the keys (a field never sits inside them).
    // A flex column, not a block: taffy lays a block's children out while measuring it, at the
    // width of their content, and a cached layout of the block then keeps them so — a long
    // question drew its options a word wide.
    let rows_element = div()
        .id(SharedString::from(format!("claude-card-rows-{id}")))
        .flex()
        .flex_col()
        .when(keyboard, |rows| {
            rows.key_context(ROWS_CONTEXT)
                .track_focus(focus)
                .on_action(
                    cx.listener(|chat, _: &SelectPrevious, _, cx| move_highlight(chat, -1, cx)),
                )
                .on_action(cx.listener(|chat, _: &SelectNext, _, cx| move_highlight(chat, 1, cx)))
                .on_action(cx.listener(|chat, _: &Confirm, window, cx| confirm(chat, window, cx)))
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
        })
        .child(rows_element);
    let card = state.cards.entry(pending.id.clone()).or_default();
    let field = render_field(&id, pending, card, ui, cx);
    let footer = match &pending.kind {
        PendingKind::Questions(questions) => {
            Some(render_question_footer(&id, questions, card, ui, cx))
        }
        _ => None,
    };
    let field_focused = card
        .field
        .iter()
        .chain(card.other.iter().flatten())
        .any(|field| field.focus_handle(cx).is_focused(window));
    let focused_card = keyboard && (focus.is_focused(window) || field_focused);
    let _ = session;
    div()
        .id(SharedString::from(format!("claude-card-{id}")))
        .flex_none()
        .w_full()
        .min_w_0()
        .flex()
        .flex_col()
        .gap(px(8.))
        .p(px(10.))
        .rounded(px(ui::RADIUS_LG))
        .bg(ui.elevated)
        .border_1()
        .border_color(if focused_card {
            UiColors::tint(ui.accent, 0.55)
        } else {
            ui.elevated_border
        })
        .shadow(ui::popover_shadow(ui))
        .on_mouse_down(gpui::MouseButton::Left, {
            let id = id.clone();
            cx.listener(move |chat, _, window, cx| {
                chat.cards.keyboard = Some(id.clone());
                // A click on a field (what to do instead, "Other") keeps the focus there (the
                // field takes it itself).
                let field_focused = chat.cards.cards.get(&id).is_some_and(|card| {
                    card.field
                        .iter()
                        .chain(card.other.iter().flatten())
                        .any(|field| field.focus_handle(cx).is_focused(window))
                });
                if !field_focused && let Some(focus) = &chat.cards.focus {
                    window.focus(focus);
                }
                cx.notify();
            })
        })
        .child(header)
        .children(body)
        .child(rows_element)
        .children(field)
        .children(footer)
        .into_any_element()
}

/// The user's choice on a plugin's card: the plugin hears it.
fn choose(chat: &mut ClaudeChat, id: &str, choice: ConfirmChoice, cx: &mut Context<ClaudeChat>) {
    if !takes_picks(chat, id) {
        return;
    }
    let session = chat.session().clone();
    session.update(cx, |session, cx| session.choose_on_card(id, choice, cx));
}

/// A plugin's card (API 0.5): its icon, the title with a dim subtitle and "waiting for you"; the
/// quote of what is answered, the text in a box; the plugin's buttons — confirm (↵), edit, reject
/// (Esc) — and its hint on the right.
#[allow(clippy::too_many_arguments)]
pub(in crate::agents::ui::cards) fn render_plugin_card(
    id: &str,
    tool: &PluginTool,
    card: &Confirmation,
    keyboard: bool,
    focus: &FocusHandle,
    ui: UiColors,
    window: &mut Window,
    cx: &mut Context<ClaudeChat>,
) -> AnyElement {
    let focused = keyboard && focus.is_focused(window);
    let mark = match &tool.icon {
        Some(path) => source_icon(&IconSource::Asset(path.clone()), ui.accent_text)
            .size(px(13.))
            .into_any_element(),
        None => icon(IconName::Plug, ui.accent_text)
            .size(px(13.))
            .into_any_element(),
    };
    let header = div()
        .flex()
        .items_center()
        .gap(px(8.))
        .min_w_0()
        .child(
            div()
                .flex_none()
                .size(px(22.))
                .rounded(px(6.))
                .flex()
                .items_center()
                .justify_center()
                .bg(UiColors::tint(ui.accent, 0.18))
                .child(mark),
        )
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
                .text_color(ui.dim)
                .child(subtitle)
        }))
        .child(div().flex_1())
        .child(ui::badge(tr("waiting for you"), ui.accent_text));
    let quote = card.quote.clone().map(|(author, text)| {
        div()
            .id(SharedString::from(format!("claude-plugin-card-quote-{id}")))
            .w_full()
            .min_w_0()
            .max_h(px(NOTE_MAX_HEIGHT))
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap(px(2.))
            .px(px(10.))
            .py(px(6.))
            .rounded(px(ui::RADIUS_SM))
            .border_l_2()
            .border_color(ui.accent)
            .bg(UiColors::tint(ui.accent, 0.06))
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
    });
    let text = div()
        .id(SharedString::from(format!("claude-plugin-card-text-{id}")))
        .w_full()
        .min_w_0()
        .max_h(px(PREVIEW_MAX_HEIGHT))
        .overflow_y_scroll()
        .flex()
        .flex_col()
        .px(px(12.))
        .py(px(9.))
        .rounded(px(ui::RADIUS_MD))
        .border_1()
        .border_color(UiColors::tint(ui.accent, 0.3))
        .bg(UiColors::tint(ui.foreground, 0.03))
        .text_color(ui.foreground)
        .child(div().w_full().min_w_0().child(card.text.clone()));
    let button = |suffix: &str| SharedString::from(format!("claude-plugin-card-{suffix}-{id}"));
    let on = |choice: ConfirmChoice| {
        let id = id.to_string();
        cx.listener(move |chat, event: &ClickEvent, _, cx| {
            if !activating(event) {
                choose(chat, &id, choice, cx)
            }
        })
    };
    let confirm = ui::primary_button(button("confirm"), card.confirm.clone(), true, ui)
        .gap(px(6.))
        .child(div().text_size(px(theme::TEXT_XS)).opacity(0.7).child("↵"))
        .on_click(on(ConfirmChoice::Confirmed));
    let edit = card.edit.clone().map(|label| {
        ui::text_button(button("edit"), label, false, ui).on_click(on(ConfirmChoice::Edit))
    });
    let reject = div()
        .id(button("reject"))
        .flex_none()
        .h(px(24.))
        .px(px(8.))
        .flex()
        .items_center()
        .rounded(px(ui::RADIUS_SM))
        .text_size(px(theme::TEXT_SM))
        .text_color(ui.text_muted)
        .cursor_pointer()
        .hover(move |style| style.bg(ui.hover).text_color(ui.foreground))
        .child(card.reject.clone())
        .on_click(on(ConfirmChoice::Rejected));
    // The buttons of the card with the keyboard take ↵ and Esc.
    let buttons = div()
        .id(button("buttons"))
        .flex()
        .items_center()
        .gap(px(8.))
        .when(keyboard, |row| {
            row.key_context(ROWS_CONTEXT)
                .track_focus(focus)
                .on_action(cx.listener(|chat, _: &Confirm, _, cx| {
                    if let Some(id) = chat.cards.keyboard.clone() {
                        choose(chat, &id, ConfirmChoice::Confirmed, cx);
                    }
                }))
                .on_action(cx.listener(|chat, _: &Dismiss, _, cx| {
                    if let Some(id) = chat.cards.keyboard.clone() {
                        choose(chat, &id, ConfirmChoice::Rejected, cx);
                    }
                }))
                .on_key_down(cx.listener(type_into_message))
        })
        .child(confirm)
        .children(edit)
        .child(reject)
        // The hint takes the rest of the row, on the right, and wraps rather than being cut off
        // ("Edit puts the text into the chat's field").
        .child(
            div()
                .flex_1()
                .min_w_0()
                .text_right()
                .text_size(px(theme::TEXT_XS))
                .text_color(ui.dim)
                .children(card.hint.clone()),
        );
    let id = id.to_string();
    div()
        .id(SharedString::from(format!("claude-card-{id}")))
        .flex_none()
        .w_full()
        .min_w_0()
        .flex()
        .flex_col()
        .gap(px(8.))
        .p(px(10.))
        .rounded(px(ui::RADIUS_LG))
        .bg(ui.elevated)
        .border_1()
        .border_color(if focused {
            UiColors::tint(ui.accent, 0.55)
        } else {
            ui.elevated_border
        })
        .shadow(ui::popover_shadow(ui))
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
