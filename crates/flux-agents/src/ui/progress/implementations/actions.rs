//! Click handlers bridging the progress strip to `cards` (single source of truth) and board hooks.

use gpui::{ClickEvent, Context, Window};

use crate::chat::AgentChat;
use crate::model::progress::{ProgressActionKind, ProgressStep};

/// Whether `event` is an activating click on an inactive window that must not confirm a choice.
/// In background UI scenarios (`FLUX_SCENARIO_BACKGROUND`), the window is a non-activating panel so
/// AppKit marks every click as `first_mouse`; real builds never compile that branch.
pub(in crate::ui::progress) fn ignores_activating_click(event: &ClickEvent) -> bool {
    #[cfg(feature = "scenario")]
    if flux_base::scenario::background() {
        return false;
    }
    crate::model::cards::activating(event)
}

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
                window.defer(cx, move |window, cx| cb(question_id, index, window, cx));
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
                window.defer(cx, move |window, cx| cb(window, cx));
            }
            cx.notify();
        }
        ProgressActionKind::ReturnToChat => {
            if let Some(cb) = chat.progress.on_return_to_chat.clone() {
                window.defer(cx, move |window, cx| cb(window, cx));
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

/// Puts away the finished steps until the list changes.
pub(in crate::ui::progress) fn dismiss_strip(
    chat: &mut AgentChat,
    steps: Vec<ProgressStep>,
    cx: &mut Context<AgentChat>,
) {
    if chat.progress.model.override_data.is_some() {
        chat.session().update(cx, |s, cx| s.save_progress(None, cx));
    }
    chat.progress.model.dismiss(steps);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn activating_clicks_stay_blocked_outside_background_scenarios() {
        let click = |first_mouse: bool| {
            ClickEvent::Mouse(gpui::MouseClickEvent {
                down: gpui::MouseDownEvent {
                    first_mouse,
                    ..Default::default()
                },
                up: Default::default(),
            })
        };
        assert!(ignores_activating_click(&click(true)));
        assert!(!ignores_activating_click(&click(false)));
    }
}
