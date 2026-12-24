//! The keys of an answer being typed out: they work from the message field too.

use gpui::prelude::*;
use gpui::{App, Context, KeyBinding, actions};

use crate::chat::AgentChat;

actions!(
    claude,
    [
        /// Holds the answer being typed, or goes on with it.
        PauseTyping,
        /// The next typing speed.
        ChangeTypingSpeed,
        /// Shows the whole answer at once.
        ShowWholeAnswer,
        /// Types the last answer once more.
        TypeAnswerAgain,
    ]
);

pub(in crate::ui::transcript) fn init(cx: &mut App) {
    let context = Some("ClaudeChat");
    flux_base::keymap::bind_keys(
        cx,
        [
            KeyBinding::new("alt-cmd-p", PauseTyping, context),
            KeyBinding::new("alt-cmd-.", ChangeTypingSpeed, context),
            KeyBinding::new("alt-cmd-enter", ShowWholeAnswer, context),
        ],
    );
}

/// The chat's handlers; without an answer to act on, the keys go on to whoever else has them.
pub(crate) fn typing_actions(root: gpui::Div, cx: &mut Context<AgentChat>) -> gpui::Div {
    root.on_action(cx.listener(|chat, _: &PauseTyping, _, cx| {
        match chat.shown_transcript().typed_answer(true) {
            Some(id) => chat.pause_typing(id, cx),
            None => cx.propagate(),
        }
    }))
    .on_action(cx.listener(|chat, _: &ShowWholeAnswer, _, cx| {
        match chat.shown_transcript().typed_answer(true) {
            Some(id) => chat.show_whole_answer(id, cx),
            None => cx.propagate(),
        }
    }))
    .on_action(cx.listener(|chat, _: &TypeAnswerAgain, _, cx| {
        match chat.shown_transcript().typed_answer(false) {
            Some(id) => chat.type_answer_again(id, cx),
            None => cx.propagate(),
        }
    }))
    .on_action(cx.listener(|chat, _: &ChangeTypingSpeed, _, cx| chat.change_typing_speed(cx)))
}
