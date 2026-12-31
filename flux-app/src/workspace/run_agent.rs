//! A failed test on its way from the run panel to a chat: which chat takes it, why it can't, and
//! the message itself. The user stays with the tests; the chat is one click away in the panel.

use flux_agent::UserInput;
use flux_agent::session::{Entry, EntryKind, UserEntry};
use gpui::{App, Context, Entity, EntityId, Subscription, Window};

use super::Workspace;
use crate::agents;
use crate::agents::session::{AgentSession, SessionEvent};
use crate::base::{agent_registry, region_guard};
use crate::i18n::{tr, trf};
use crate::run::api::{AgentTarget, TestMessage, TestReceiver};

impl Workspace {
    /// The card of a failed test is open: it says where the test would go, and keeps up with the
    /// agents until it closes.
    pub(super) fn watch_test_target(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.tell_test_target(window, cx);
        let agents = self.claude.clone();
        self.run.agents = Some(cx.observe_in(&agents, window, |this, _, window, cx| {
            match this.run.panel.read(cx).asks_agent() {
                true => this.tell_test_target(window, cx),
                false => this.run.agents = None,
            }
        }));
    }

    /// Another tab is in front: the open card names the chat that is the current one now.
    pub(super) fn follow_test_target(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.run.agents.is_some() {
            self.tell_test_target(window, cx);
        }
    }

    fn tell_test_target(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let target = self.test_target(window, cx);
        self.run
            .panel
            .update(cx, |panel, cx| panel.set_agent(target, cx));
    }

    fn test_target(&self, window: &Window, cx: &App) -> AgentTarget {
        let session = self
            .receiving_chat(window, cx)
            .map(|chat| chat.read(cx).session().clone());
        AgentTarget {
            chat: session
                .as_ref()
                .map(|it| (it.entity_id(), it.read(cx).title().to_string())),
            chat_refuses: session.and_then(|session| self.chat_refusal(&session, cx)),
            new_refuses: self.new_chat_refusal(cx),
        }
    }

    fn chat_refusal(&self, session: &Entity<AgentSession>, cx: &App) -> Option<String> {
        let session = session.read(cx);
        if session.is_flow() || session.launch_status().is_some() {
            return Some(tr("This chat is read-only. Send the test to a new one.").into());
        }
        blocked(session.agent_id().as_str(), cx)
    }

    fn new_chat_refusal(&self, cx: &App) -> Option<String> {
        if !agents::enabled(cx) {
            return Some(tr("Agents are off. Turn one on in Settings → Agents.").into());
        }
        let store = self.claude.read(cx);
        if !store.is_ready(cx) {
            let text = match store.any_enabled_agent_checking(cx) {
                true => tr("The agent isn’t ready yet. Try again in a moment."),
                false => tr("No agent is ready to take a task. Connect one in Settings → Agents."),
            };
            return Some(text.into());
        }
        let agent = agent_registry::default_factory(cx).descriptor().id.clone();
        blocked(agent.as_str(), cx)
    }

    /// The session of the chat named on the button, if it is still open.
    fn open_session(&self, id: EntityId, cx: &App) -> Option<Entity<AgentSession>> {
        let session = self.claude.read(cx).session(id)?;
        let open = self.claude_chat(session, cx).is_some();
        open.then(|| session.clone())
    }

    /// The test goes to its chat; the chat queues it while the agent works. If it can't go, the
    /// card in the panel says why.
    pub(super) fn send_failed_test(
        &mut self,
        message: &TestMessage,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let target = self.test_target(window, cx);
        let named = match message.to {
            TestReceiver::Current => target.chat.as_ref().map(|(chat, _)| *chat),
            TestReceiver::Chat(chat) => Some(chat),
            TestReceiver::New => None,
        };
        let session = match named {
            Some(chat) => self
                .open_session(chat, cx)
                .filter(|session| self.chat_refusal(session, cx).is_none()),
            None if target.new_refuses.is_some() => None,
            None => self.claude.update(cx, |store, cx| store.new_session(cx)),
        };
        let Some(session) = session else {
            return self
                .run
                .panel
                .update(cx, |panel, cx| panel.refused(message, target, window, cx));
        };
        let id = session.entity_id();
        if named.is_none() {
            self.run.quiet_chat = Some(id);
        }
        let text = compose(message.test.name(), &message.snapshot);
        let returned = self.watch_returned(message, text.clone(), &session, cx);
        self.run.panel.update(cx, |panel, cx| {
            panel.sent(message, id, returned, window, cx)
        });
        let input = UserInput {
            text,
            images: Vec::new(),
            priority: None,
        };
        // Once the chat of a new session is there: a message refused at once goes to its field.
        cx.defer(move |cx| session.update(cx, |session, cx| session.send(input, cx)));
    }

    /// The agent may refuse the message later, and stopping it gives back what still waited: then
    /// the text is in the chat's field, and the panel doesn't say any more that it went. Nor does it
    /// once the user takes the message out of the chat's queue.
    fn watch_returned(
        &mut self,
        message: &TestMessage,
        text: String,
        session: &Entity<AgentSession>,
        cx: &mut Context<Self>,
    ) -> Subscription {
        let message = message.clone();
        let before = session
            .read(cx)
            .model()
            .entries
            .iter()
            .map(|it| it.id)
            .max();
        let mut waits = true;
        cx.subscribe(session, move |this, session, event, cx| match event {
            SessionEvent::Unsent(inputs) => {
                if inputs.iter().any(|input| input.text.contains(&text)) {
                    let panel = &this.run.panel;
                    panel.update(cx, |panel, cx| panel.returned(&message, cx));
                    this.show_message(
                        tr("The test wasn’t sent: its text is in the chat’s message field").into(),
                        cx,
                    );
                }
            }
            SessionEvent::Changed if waits => {
                let Some(user) = sent(&session.read(cx).model().entries, before, &text) else {
                    return;
                };
                waits = user.queued || user.cancelled;
                if user.cancelled {
                    this.check_taken_back(&message, before, text.clone(), &session, cx);
                }
            }
            _ => {}
        })
    }

    /// The message left the chat's queue. «Send Now» takes it out as well and sends it again at once:
    /// the chat's field does so while it hears of the same change.
    fn check_taken_back(
        &self,
        message: &TestMessage,
        before: Option<u64>,
        text: String,
        session: &Entity<AgentSession>,
        cx: &mut Context<Self>,
    ) {
        let (panel, message) = (self.run.panel.downgrade(), message.clone());
        let session = session.downgrade();
        cx.defer(move |cx| {
            let taken = session.read_with(cx, |session, _| {
                let user = sent(&session.model().entries, before, &text);
                user.is_some_and(|user| user.cancelled)
            });
            if taken.unwrap_or(false) {
                panel
                    .update(cx, |panel, cx| panel.returned(&message, cx))
                    .ok();
            }
        });
    }
}

/// The last message with `text` among those that came after `before`.
fn sent<'a>(entries: &'a [Entry], before: Option<u64>, text: &str) -> Option<&'a UserEntry> {
    let new = entries.iter().rev().filter(|entry| Some(entry.id) > before);
    new.filter_map(|entry| match &entry.kind {
        EntryKind::User(user) => Some(user),
        _ => None,
    })
    .find(|user| user.text.contains(text))
}

/// The country check doesn't let the agent go.
fn blocked(agent: &str, cx: &App) -> Option<String> {
    let refusal = region_guard::verdict_for(agent, cx).refusal()?;
    Some(refusal.message_for(&agent_registry::display_name(agent, cx)))
}

/// What the chat gets: where it is from, then the snapshot as a block of code.
fn compose(name: &str, snapshot: &str) -> String {
    let name = match name.is_empty() {
        true => tr("The file didn’t run"),
        false => name,
    };
    let fence = fence(snapshot);
    let head = trf("From tests · {0}", &[&name]);
    format!("{head}\n\n{fence}\n{}\n{fence}", snapshot.trim_end())
}

/// Longer than any row of backticks inside, so that the output of a test can't end the block.
fn fence(text: &str) -> String {
    let longest = text
        .split(|letter| letter != '`')
        .map(str::len)
        .max()
        .unwrap_or(0);
    "`".repeat(longest.max(2) + 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failed_test_is_signed_and_stays_in_its_block() {
        assert_eq!(
            compose("reads_a_pair", "test: a\ncmd: cargo test\n"),
            "From tests · reads_a_pair\n\n```\ntest: a\ncmd: cargo test\n```"
        );
        let quoted = compose("docs", "left: ```rust\nright: ````");
        assert!(quoted.contains("\n\n`````\nleft:"));
        assert!(quoted.ends_with("\n`````"));
    }

    fn message(id: u64, text: &str, queued: bool, cancelled: bool) -> Entry {
        let kind = EntryKind::User(UserEntry {
            uuid: None,
            sender: None,
            text: text.into(),
            images: Vec::new(),
            queued,
            cancelled,
            at: None,
        });
        Entry { id, kind }
    }

    /// Taken out of the queue, sent again at once by «Send Now», or the same test sent before.
    #[test]
    fn the_last_message_of_the_test_tells_whether_it_went() {
        let waits = [message(7, "test: a", true, false)];
        assert!(sent(&waits, None, "test: a").is_some_and(|user| user.queued));
        let taken = [message(7, "test: a", false, true)];
        assert!(sent(&taken, Some(6), "test: a").is_some_and(|user| user.cancelled));
        let again = [
            message(7, "test: a", false, true),
            message(8, "Look: test: a", false, false),
            message(9, "test: b", true, false),
        ];
        let user = sent(&again, Some(6), "test: a").unwrap();
        assert!(!user.cancelled && !user.queued);
        assert!(sent(&again, Some(8), "test: a").is_none());
        assert!(sent(&[], None, "test: a").is_none());
    }
}
