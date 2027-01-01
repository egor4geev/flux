use flux_agent::EntryId;
use gpui::{Context, Window};

use crate::cards;
use crate::chat::AgentChat;
use crate::ui::cards::show_question;

impl AgentChat {
    /// A notification about the session led here: the question that waits takes the keyboard, over
    /// the session's own conversation. A message being written keeps it.
    pub fn show_waiting(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.session().read(cx).model().pending.is_empty() {
            return;
        }
        while !self.agents.is_empty() {
            self.agent_back(window, cx);
        }
        if self.composer().read(cx).is_empty(cx) {
            let session = self.session().clone();
            cards::take_focus(&mut self.cards, session.read(cx).model(), window);
        }
        cx.notify();
    }

    /// The console led here to answer `request`: its card is the open one and has the keys. A
    /// message being written keeps them, and so does the field when the user has come to `write`.
    pub fn show_question(
        &mut self,
        request: &str,
        write: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        while !self.agents.is_empty() {
            self.agent_back(window, cx);
        }
        let keys = !write && self.composer().read(cx).is_empty(cx);
        let session = self.session().clone();
        let model = session.read(cx).model();
        show_question(&mut self.cards, model, request, keys, window, cx);
        cx.notify();
    }

    /// A click on the session's status: the conversation scrolls to what works or waits (`id`);
    /// a subagent's view in sight goes back to the session first.
    pub fn reveal_activity(&mut self, id: EntryId, window: &mut Window, cx: &mut Context<Self>) {
        while !self.agents.is_empty() {
            self.agent_back(window, cx);
        }
        // The click took the focus off the message field (a click in the chat focuses the chat):
        // typing goes on there.
        self.focus_composer(window, cx);
        // Highlighted for a moment, then the highlight fades.
        let at = self.transcript.reveal_highlighted(id);
        cx.notify();
        cx.spawn(async move |chat, cx| {
            cx.background_executor()
                .timer(crate::transcript::REVEALED_HOLD)
                .await;
            chat.update(cx, |_, cx| cx.notify()).ok();
            cx.background_executor()
                .timer(crate::transcript::REVEALED_FADE)
                .await;
            chat.update(cx, |chat, cx| {
                chat.transcript.end_highlight(at);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
}
