use std::path::Path;

use flux_agent::SavedSession;
use gpui::{Context, Entity, Window};

use super::Workspace;
use crate::agents::chat::AgentChat;
use crate::agents::console::{AgentConsole, AgentConsoleEvent, SessionRef};
use crate::agents::session::AgentSession;
use crate::agents::{self, AgentStore};
use crate::base::dialog::Dialog;
use crate::i18n::{tr, trf};

impl Workspace {
    /// The chat of a session with the question the console showed open in it.
    fn open_question(
        &mut self,
        session: &Entity<AgentSession>,
        request: &str,
        write: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let chat = self.open_claude_session(session, window, cx);
        chat.update(cx, |chat, cx| {
            chat.show_question(request, write, window, cx)
        });
    }

    fn saved_in_terminal(
        &mut self,
        saved: &SavedSession,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // The session's own agent resumes it, not the default one.
        let agent_id = saved.agent_id.as_str();
        let store = self.claude.read(cx);
        let found = store
            .agent_state(agent_id)
            .is_some_and(|state| state.cli.executable().is_some());
        if let Some(factory) = crate::base::agent_registry::factory(agent_id, cx).filter(|_| found)
        {
            let cwd = store.root().map(Path::to_path_buf).unwrap_or_default();
            let settings = crate::base::agent_registry::agent_settings(agent_id, cx);
            if let Some(cmd) = factory.terminal_resume_command(&settings, &cwd, Some(&saved.id)) {
                self.claude_in_terminal(factory, agents::format_terminal_command(&cmd), window, cx);
            }
        }
    }

    pub(super) fn on_claude_console_event(
        &mut self,
        console: &Entity<AgentConsole>,
        event: &AgentConsoleEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // Review and Rollback act on the last turn: a conversation not in memory (restored and
        // not shown yet, or let go out of sight) is read first.
        if let AgentConsoleEvent::Review(session) | AgentConsoleEvent::Rollback(session) = event
            && !session.read(cx).has_history()
        {
            let read = session.update(cx, |session, cx| session.when_loaded(cx));
            let (console, event) = (console.clone(), event.clone());
            cx.spawn_in(window, async move |this, cx| {
                if read.await.is_ok() {
                    this.update_in(cx, |this, window, cx| {
                        this.on_claude_console_event(&console, &event, window, cx)
                    })
                    .ok();
                }
            })
            .detach();
            return;
        }
        match event {
            AgentConsoleEvent::NewSession => self.new_claude_session(window, cx),
            AgentConsoleEvent::NewSessionInFolder(folder_id) => {
                let started = self.claude.update(cx, |store, cx| {
                    store.new_session_in_folder(folder_id, None, None, cx)
                });
                if started.is_none() {
                    self.show_console(window, cx);
                }
            }
            AgentConsoleEvent::Open(target) => self.open_session_ref(target, window, cx),
            AgentConsoleEvent::OpenQuestion {
                session,
                request,
                write,
            } => self.open_question(session, request, *write, window, cx),
            AgentConsoleEvent::PluginAction {
                session,
                plugin,
                action,
            } => super::plugin_chats::run_action(self, session, plugin, action, window, cx),
            AgentConsoleEvent::Show(target) => {
                // A saved session resumes later ([`AgentStoreEvent::SessionAdded`]).
                self.claude_keep_console_focus = matches!(target, SessionRef::Saved(_));
                self.open_session_ref(target, window, cx);
                self.refocus_console(window, cx);
            }
            AgentConsoleEvent::Close(target) => self.close_from_console(target, window, cx),
            AgentConsoleEvent::Rename(target) => {
                if let Some(session) = self.live_session_of(target, window, cx) {
                    self.rename_session(session, window, cx);
                }
            }
            AgentConsoleEvent::OpenInTerminal(target) => match target {
                SessionRef::Live(session) => self.session_in_terminal(session.clone(), window, cx),
                SessionRef::Saved(saved) => self.saved_in_terminal(saved, window, cx),
            },
            AgentConsoleEvent::Stop(session) => session.update(cx, |it, cx| it.interrupt(cx)),
            AgentConsoleEvent::Archive(target) => self.archive_session(target, window, cx),
            AgentConsoleEvent::Review(session) => {
                if let Some((chat, turn)) = self.last_turn_of(session, window, cx) {
                    chat.update(cx, |chat, cx| chat.review_turn(turn, None, window, cx));
                }
            }
            AgentConsoleEvent::Rollback(session) => {
                if let Some((chat, turn)) = self.last_turn_of(session, window, cx) {
                    chat.update(cx, |chat, cx| chat.rollback_turn(turn, None, window, cx));
                }
            }
            AgentConsoleEvent::LiveRun { run, action, .. } => {
                self.on_live_run(*run, *action, window, cx)
            }
            AgentConsoleEvent::Hide => self.hide_console(window, cx),
            AgentConsoleEvent::Dismiss => self.focus_active(window, cx),
        }
    }

    /// The chat of a session (its tab opened when it has none) and the end of its last turn: the
    /// console's Review and Rollback act on it as the "Done" card does.
    fn last_turn_of(
        &mut self,
        session: &Entity<crate::agents::session::AgentSession>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<(Entity<AgentChat>, flux_agent::EntryId)> {
        let turn = session
            .read(cx)
            .model()
            .entries
            .iter()
            .rev()
            .find(|entry| matches!(entry.kind, flux_agent::EntryKind::TurnEnd(_)))
            .map(|entry| entry.id)?;
        let chat = match self.claude_chat(session, cx) {
            Some(chat) => chat,
            None => self.open_claude_session(session, window, cx),
        };
        Some((chat, turn))
    }

    /// The console's "Archive": out of "Now" into the archive. A live session is unloaded first —
    /// its tab closes, its process stops (asked when Claude works).
    fn archive_session(
        &mut self,
        target: &SessionRef,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let session = match target {
            SessionRef::Saved(saved) => {
                let id = saved.id.clone();
                return self.claude.update(cx, |store, cx| store.archive(&id, cx));
            }
            SessionRef::Live(session) => session.clone(),
        };
        if !AgentStore::keeps_running(session.read(cx)) {
            return self.unload_and_archive(&session, window, cx);
        }
        let (title, agent_name) = {
            let s = session.read(cx);
            (s.title(), s.descriptor().name.clone())
        };
        let answer = Dialog::warning(trf("Archive “{0}”?", &[&title]))
            .message(trf(
                "{0} is working in this session. Archiving it stops {0}. Its changes stay.",
                &[&agent_name],
            ))
            .danger(tr("Stop and Archive"))
            .cancel(tr("Cancel"))
            .show(window, cx);
        cx.spawn_in(window, async move |this, cx| {
            if answer.await == Some(0) {
                this.update_in(cx, |this, window, cx| {
                    this.unload_and_archive(&session, window, cx)
                })
                .ok();
            }
        })
        .detach();
    }

    /// The console's Close: the session leaves "Now" for the history; a live one ends (asked when
    /// Claude works) and its tab closes.
    fn close_from_console(
        &mut self,
        target: &SessionRef,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let session = match target {
            SessionRef::Saved(_) => {
                return self
                    .claude
                    .update(cx, |store, cx| store.close_from_console(target, cx));
            }
            SessionRef::Live(session) => session.clone(),
        };
        if !AgentStore::keeps_running(session.read(cx)) {
            return self.end_from_console(&session, window, cx);
        }
        let (title, agent_name) = {
            let s = session.read(cx);
            (s.title(), s.descriptor().name.clone())
        };
        let answer = Dialog::warning(trf("Stop “{0}”?", &[&title]))
            .message(trf(
                "{0} is working in this session. Closing it stops {0}. Its changes stay.",
                &[&agent_name],
            ))
            .danger(tr("Stop and Close"))
            .cancel(tr("Cancel"))
            .show(window, cx);
        cx.spawn_in(window, async move |this, cx| {
            if answer.await == Some(0) {
                this.update_in(cx, |this, window, cx| {
                    this.end_from_console(&session, window, cx)
                })
                .ok();
            }
        })
        .detach();
    }

    fn end_from_console(
        &mut self,
        session: &Entity<crate::agents::session::AgentSession>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(chat) = self.claude_chat(session, cx) {
            self.drop_claude_chat(&chat, window, cx);
        }
        let target = SessionRef::Live(session.clone());
        self.claude
            .update(cx, |store, cx| store.close_from_console(&target, cx));
        self.save_claude_sessions(cx);
    }

    /// The keyboard back to the console (a click there showed a session's tab).
    pub(super) fn refocus_console(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.left.console_open() {
            self.claude_console
                .update(cx, |console, cx| console.focus(window, cx));
        }
    }

    fn unload_and_archive(
        &mut self,
        session: &Entity<crate::agents::session::AgentSession>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let id = session.read(cx).session_id().map(str::to_string);
        if let Some(chat) = self.claude_chat(session, cx) {
            self.drop_claude_chat(&chat, window, cx);
        }
        self.claude.update(cx, |store, cx| {
            store.unload(session, cx);
            if let Some(id) = &id {
                store.archive(id, cx);
            }
        });
        self.save_claude_sessions(cx);
    }
}
