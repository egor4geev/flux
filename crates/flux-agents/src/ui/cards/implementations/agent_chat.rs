use flux_agent::session::PendingKind;
use gpui::{Context, Entity, Window};

use crate::api::ComposerEvent;
use crate::chat::AgentChat;
use crate::composer::Composer;
use crate::model::cards::{Reply, message_answer, reply_to, task_call};
use crate::ui::cards::{dismiss, pending_of, reply_to_question, send_answer, take_recommended};

impl AgentChat {
    /// What a message answers now: the question of the card with the keys. A plugin's card is
    /// answered only by its own buttons.
    fn reply(&self, cx: &Context<Self>) -> Option<Reply> {
        let session = self.session().read(cx);
        let id = self.cards.keyboard.as_deref()?;
        if session.plugin_tools().card(id).is_some() {
            return None;
        }
        let pending = session.model().pending(id)?;
        let step = self.cards.cards.get(id).map_or(0, |card| card.step);
        let asked = self.cards.asked.as_deref() == Some(id);
        Some(reply_to(pending, step, asked))
    }

    /// The message field learns what it answers; called as the chat is drawn.
    pub(crate) fn sync_reply(&mut self, cx: &mut Context<Self>) {
        let reply = self.reply(cx);
        self.composer()
            .clone()
            .update(cx, |composer, cx| composer.set_reply(reply, cx));
    }

    /// What the message field asks while the agent waits.
    pub(crate) fn on_composer_event(
        &mut self,
        _: &Entity<Composer>,
        event: &ComposerEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            ComposerEvent::Reply { id, text } => {
                self.cards.asked = None;
                let Some(pending) = pending_of(self, id, cx) else {
                    return;
                };
                if let PendingKind::Questions(questions) = &pending.kind {
                    return reply_to_question(self, id, questions, text, window, cx);
                }
                let kind = reply_to(&pending, 0, false).kind;
                if let Some(answer) = message_answer(kind, text) {
                    send_answer(self, id, answer, cx);
                }
            }
            ComposerEvent::TakeRecommended => take_recommended(self, false, window, cx),
            ComposerEvent::Decline => {
                if let Some(id) = self.cards.keyboard.clone() {
                    dismiss(self, &id, cx);
                }
            }
            ComposerEvent::DropReply => self.cards.asked = None,
        }
        cx.notify();
    }

    /// A row of "In the background" (part 10.5): an agent's conversation on the chat's place, a
    /// command's card in the conversation. The CLI names the task's call right after it lists the
    /// task; until then the click does nothing.
    pub(crate) fn show_background_task(
        &mut self,
        task_id: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let call = {
            let model = self.session().read(cx).model();
            task_call(model, &model.entries, task_id)
        };
        match call {
            Some((entry, true)) => self.open_agent(entry, window, cx),
            Some((entry, false)) => self.reveal_activity(entry, window, cx),
            None => {}
        }
    }
}
