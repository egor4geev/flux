//! Click handlers bridging the progress strip to `cards` (single source of truth) and board hooks.

use gpui::{Context, Window};

use crate::chat::AgentChat;
use crate::model::progress::{ProgressActionKind, count_turns};

/// Executes a progress strip button action.
pub(in crate::ui::progress) fn run_action(
    chat: &mut AgentChat,
    kind: ProgressActionKind,
    step_count: usize,
    window: &mut Window,
    cx: &mut Context<AgentChat>,
) {
    match kind {
        ProgressActionKind::PendingOption { pending_id, index } => {
            crate::ui::cards::answer_pending_option(chat, &pending_id, index, window, cx);
        }
        ProgressActionKind::CustomOption { question_id, index } => {
            if chat.progress.model.mark_custom_answered(&question_id)
                && let Some(cb) = chat.progress.on_answer_custom.clone()
            {
                cb(question_id, index, window, cx);
            }
            cx.notify();
        }
        ProgressActionKind::CustomAction(index) => {
            if let Some(cb) = chat.progress.on_custom_action.clone() {
                cb(index, window, cx);
            }
            cx.notify();
        }
        ProgressActionKind::ShowBoard => {
            if let Some(cb) = chat.progress.on_show_board.clone() {
                cb(window, cx);
            }
            cx.notify();
        }
        ProgressActionKind::ReturnToChat => {
            if let Some(cb) = chat.progress.on_return_to_chat.clone() {
                cb(window, cx);
            }
            cx.notify();
        }
        ProgressActionKind::ExpandQuestion => {
            set_drawer_open(chat, true, step_count, cx);
        }
    }
}

/// Toggles the expandable drawer with spring disclosure animation.
pub(in crate::ui::progress) fn toggle_drawer(
    chat: &mut AgentChat,
    step_count: usize,
    cx: &mut Context<AgentChat>,
) {
    let open = !chat.progress.model.is_expanded();
    set_drawer_open(chat, open, step_count, cx);
}

pub(in crate::ui::progress) fn set_drawer_open(
    chat: &mut AgentChat,
    open: bool,
    step_count: usize,
    cx: &mut Context<AgentChat>,
) {
    chat.progress.model.set_expanded(open);
    chat.progress.disclosure.toggled((), open);
    chat.progress
        .disclosure
        .rows_changed(|_| open.then_some(0..step_count));
    cx.notify();
}

/// Dismisses a completed strip for the current turn.
pub(in crate::ui::progress) fn dismiss_strip(chat: &mut AgentChat, cx: &mut Context<AgentChat>) {
    let turns = count_turns(chat.session().read(cx).model());
    chat.progress.model.dismiss(turns);
    cx.notify();
}

/// Opens the composer in reply mode for a strip-owned session question ("Your answer…").
pub(in crate::ui::progress) fn write_custom_reply(
    chat: &mut AgentChat,
    pending_id: &str,
    window: &mut Window,
    cx: &mut Context<AgentChat>,
) {
    chat.progress.model.set_expanded(false);
    crate::ui::cards::write_pending_answer(chat, pending_id, window, cx);
}

/// Navigates to a board anchor when the user clicks a step row that carries a `target`.
pub(in crate::ui::progress) fn click_step(
    chat: &mut AgentChat,
    target: String,
    window: &mut Window,
    cx: &mut Context<AgentChat>,
) {
    if let Some(cb) = chat.progress.on_step_click.clone() {
        cb(target, window, cx);
    }
}
