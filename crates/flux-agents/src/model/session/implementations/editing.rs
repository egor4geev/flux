//! A message edited and sent again: the conversation goes on from just before it, in a new process.

use std::time::Duration;

use flux_agent::{AgentEvent, Change, EntryId, EntryKind, Status, UserInput};
use gpui::{AppContext, AsyncApp, Context, Task, WeakEntity};

use crate::api::{CallEnd, SessionEvent};
use crate::model::session::{AgentSession, EditPoint, Restart};
use crate::services::session::find_edit_point;
use flux_base::i18n::tr;

/// How long the old process has to go by itself: its turn is cut away, there is nothing to finish.
const EXIT_WAIT: Duration = Duration::from_secs(3);

impl AgentSession {
    /// Where the message `id` can be edited from (its parent in the saved conversation).
    pub fn edit_point(
        &self,
        id: EntryId,
        cx: &mut Context<Self>,
    ) -> Task<Result<EditPoint, String>> {
        if !self.factory.capabilities().edit_and_resend {
            return Task::ready(Err(
                tr("Editing messages isn't supported by this agent").to_string()
            ));
        }
        let uuid = self
            .model
            .entries
            .iter()
            .find_map(|entry| match &entry.kind {
                EntryKind::User(user) if entry.id == id => Some(user.uuid.clone()),
                _ => None,
            });
        let Some(uuid) = uuid else {
            return Task::ready(Err(tr("The message isn't in the conversation").to_string()));
        };
        let Some(session_id) = self.model.info.session_id.clone() else {
            return Task::ready(Ok(EditPoint {
                from: id,
                resume_at: None,
            }));
        };
        let missing = tr("The session's record doesn't have this message").to_string();
        let Some(uuid) = uuid else {
            return Task::ready(Err(missing));
        };
        let factory = self.factory.clone();
        let settings = self.options.settings.clone();
        let cwd = self.options.cwd.clone();
        cx.background_spawn(async move {
            find_edit_point(factory, settings, cwd, session_id, uuid, id, missing)
        })
    }

    /// Sends an edited message: drops entries from `point.from` onward and restarts the backend
    /// cut at `point.resume_at`.
    pub fn send_edited(&mut self, point: EditPoint, input: UserInput, cx: &mut Context<Self>) {
        if self.is_flow() || self.launch_status().is_some() {
            return;
        }
        self.held.retain(|id| *id < point.from);
        let dropped: Vec<EntryId> = self
            .shells
            .keys()
            .filter(|id| **id >= point.from)
            .copied()
            .collect();
        for id in dropped {
            if let Some(run) = self.shells.remove(&id)
                && let Some(process) = &run.process
            {
                process.stop();
            }
        }
        let unsent = self.drop_held();
        if !unsent.is_empty() {
            cx.emit(SessionEvent::Unsent(unsent));
        }
        let working = self.model.is_working();
        let mut changes = self.model.truncate_from(point.from);
        // In the chat at once, however long the old process takes.
        let (edited, shown) = self.show_waiting(input, None);
        changes.extend(shown);
        // Before the chat hears of it: from here on nothing starts without the cut.
        self.restart = Some(Restart {
            resume_at: point.resume_at,
            input: Some(edited),
            wait: None,
        });
        self.emit(changes, cx);
        if let Some(conn) = &self.connection {
            if working {
                let _ = conn.interrupt();
            }
            conn.close();
            self.limit_old_process(cx);
        } else if !self.stopping.killing {
            self.restart_now(cx);
        }
        // Otherwise the old process is on its way out: its end starts the new one.
    }

    /// Ends the old process, with everything it started, once its time is up.
    fn limit_old_process(&mut self, cx: &mut Context<Self>) {
        let wait = cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            cx.background_executor().timer(EXIT_WAIT).await;
            this.update(cx, |this, cx| {
                if this.restart.is_some()
                    && let Some(conn) = this.connection.take()
                {
                    this.end_plugin_calls(None, CallEnd::Withdrawn, cx);
                    this.end_process(conn, cx);
                }
            })
            .ok();
        });
        if let Some(restart) = &mut self.restart {
            restart.wait = Some(wait);
        }
    }

    /// The edited message, if it still waits for the old process to end: out of the chat too.
    pub(in crate::model::session) fn take_edited(&mut self) -> Option<UserInput> {
        let edited = self.restart.as_mut()?.input.take()?;
        self.take_out(std::slice::from_ref(&edited));
        Some(edited.input)
    }

    /// The chat closes: nothing starts after the old process any more, and the edited message comes
    /// back. The saved conversation is whole, its next chat shows it so.
    pub(in crate::model::session) fn drop_edit(&mut self) -> Option<UserInput> {
        let edited = self.take_edited();
        self.restart = None;
        edited
    }

    /// The agent is blocked before the old process has gone: nothing follows it, and the edited
    /// message comes back. What was cut away stays forgotten for a start that is allowed later.
    pub(in crate::model::session) fn block_edit(&mut self) -> Option<UserInput> {
        let edited = self.take_edited();
        if let Some(restart) = self.restart.take() {
            self.cut(restart.resume_at);
        }
        edited
    }

    pub(in crate::model::session) fn restart_now(&mut self, cx: &mut Context<Self>) {
        let edited = self.take_edited();
        let Some(restart) = self.restart.take() else {
            return;
        };
        // Before anything else: a finished `!` command may be what starts the process.
        self.cut(restart.resume_at);
        // Only the messages made it look at work, and the start may be put off or refused.
        self.model.status = Status::Exited { code: Some(0) };
        let mut waited = Vec::new();
        if let Some(edited) = edited {
            self.note_user_send(cx);
            waited.push((edited, None));
        }
        waited.extend(self.take_held());
        self.start_and_send(waited, cx);
        self.emit(vec![Change::Entries, Change::Queue, Change::Status], cx);
    }

    /// The agent goes on from `resume_at`, or from nothing: what came after it has left the chat.
    /// Whichever start succeeds later, it isn't to remember more.
    fn cut(&mut self, resume_at: Option<String>) {
        if resume_at.is_none() {
            self.model.info.session_id = None;
            self.options.resume = false;
            self.options.session_id = self.factory.new_session_id();
        }
        self.options.resume_at = resume_at;
        self.resume_saved();
    }

    /// A turn begins, and the agent has saved its message: from now on the conversation goes on
    /// from there by itself.
    pub(in crate::model::session) fn note_cut(&mut self, event: &AgentEvent) {
        if matches!(event, AgentEvent::SessionInit { .. }) {
            self.options.resume_at = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;

    fn input(text: &str) -> UserInput {
        UserInput {
            text: text.into(),
            ..Default::default()
        }
    }

    /// The user's messages in the chat, and whether each waits in the queue.
    fn shown(session: &AgentSession) -> Vec<(&str, bool)> {
        let of_user = |entry| match entry {
            &flux_agent::Entry {
                kind: EntryKind::User(ref user),
                ..
            } => Some((user.text.as_str(), user.queued)),
            _ => None,
        };
        session.model.entries.iter().filter_map(of_user).collect()
    }

    #[test]
    fn an_edited_message_is_in_the_chat_while_the_old_process_ends() {
        let factory = Arc::new(flux_codex::CodexFactory::new());
        let mut session = AgentSession::idle(factory, Default::default(), None, true);
        session.model.status = Status::Starting;
        let (edited, _) = session.show_waiting(input("edited"), None);
        session.restart = Some(Restart {
            resume_at: Some("cut".into()),
            input: Some(edited),
            wait: None,
        });
        // What is written next goes behind it, not into its place.
        assert!(session.holds_sends());
        session.hold(input("after it"), None);
        assert_eq!(shown(&session), [("edited", false), ("after it", true)]);
        // Both leave the chat to be sent, in this order.
        assert_eq!(session.take_edited(), Some(input("edited")));
        assert_eq!(shown(&session), [("after it", true)]);
        let held = session.take_held();
        assert_eq!(held.len(), 1);
        assert_eq!(held[0].0, input("after it"));
        assert!(shown(&session).is_empty() && session.drop_edit().is_none());
        assert!(!session.holds_sends());
    }

    #[test]
    fn a_block_before_the_old_process_ends_keeps_the_cut() {
        let blocked = |resume_at: Option<&str>| {
            let factory = Arc::new(flux_codex::CodexFactory::new());
            let mut session = AgentSession::idle(factory, Default::default(), None, true);
            session.model.info.session_id = Some("whole".into());
            let (edited, _) = session.show_waiting(input("edited"), None);
            session.restart = Some(Restart {
                resume_at: resume_at.map(str::to_owned),
                input: Some(edited),
                wait: None,
            });
            assert_eq!(session.block_edit(), Some(input("edited")));
            assert!(shown(&session).is_empty() && !session.holds_sends());
            // The country is allowed again, and the user sends.
            session.resume_saved();
            session
        };
        let session = blocked(Some("cut"));
        assert!(session.options.resume && session.cli_id() == Some("whole"));
        assert_eq!(session.options.resume_at.as_deref(), Some("cut"));
        // The first message was edited: the old conversation is left for good.
        let session = blocked(None);
        assert!(!session.options.resume && session.cli_id().is_none());
    }

    #[test]
    fn the_cut_waits_for_the_start_that_succeeds() {
        let factory = Arc::new(flux_codex::CodexFactory::new());
        let mut session = AgentSession::idle(factory, Default::default(), None, true);
        session.model.info.session_id = Some("whole".into());
        session.cut(Some("cut".into()));
        // The start was put off, refused or failed: the next one is told the same.
        session.resume_saved();
        assert_eq!(session.options.session_id.as_deref(), Some("whole"));
        assert_eq!(session.options.resume_at.as_deref(), Some("cut"));
        // A turn on the cut conversation: the next process goes on from its end.
        session.note_cut(&AgentEvent::Idle);
        assert!(session.options.resume && session.options.resume_at.is_some());
        session.note_cut(&AgentEvent::SessionInit {
            session_id: Some("whole".into()),
            model: None,
            mode: None,
            effort: None,
            version: None,
            tools: Vec::new(),
            terminal_commands: Vec::new(),
            mcp_servers: Vec::new(),
        });
        assert!(session.options.resume_at.is_none());
        // The first message edited: no start goes back to the old conversation.
        session.cut(None);
        session.resume_saved();
        assert!(!session.options.resume && session.cli_id().is_none());
    }
}
