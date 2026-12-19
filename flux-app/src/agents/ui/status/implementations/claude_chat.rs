use flux_agent::EntryId;
use gpui::{Context, Window};

use crate::agents::chat::ClaudeChat;

impl ClaudeChat {
    /// A click on the session's status: the conversation scrolls to what works or waits (`id`);
    /// a subagent's view in sight goes back to the session first.
    pub(crate) fn reveal_activity(
        &mut self,
        id: EntryId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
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
                .timer(crate::agents::transcript::REVEALED_HOLD)
                .await;
            chat.update(cx, |_, cx| cx.notify()).ok();
            cx.background_executor()
                .timer(crate::agents::transcript::REVEALED_FADE)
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
