use std::ops::ControlFlow;
use std::path::{Path, PathBuf};

use gpui::{
    App, Context, Entity, EntityId, SharedString, Subscription, WeakEntity, Window, prelude::*,
};

use super::{Tab, TabItem, Workspace};
use crate::agents::chat::{AgentChat, AgentChatEvent};
use crate::agents::console::{AgentConsole, SessionRef};
use crate::agents::session::AgentSession;
use crate::agents::{self, AgentStore, AgentStoreEvent};
use crate::base::dialog::Dialog;
use crate::base::notification_center::NotificationGroup;
use crate::base::notifications::Notification;
use crate::frame::launchpad;
use crate::i18n::{tr, trf};

// --- Claude Code (stage 9) ---

impl Workspace {
    /// The Claude actions of the window. Those of a session are there only while one is current
    /// (the palette lists what can run); with Claude Code off in the settings, none are.
    pub(super) fn claude_actions(
        root: gpui::Div,
        has_chat: bool,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let root = root
            .on_action(cx.listener(|this, _: &agents::ToggleClaude, window, cx| {
                this.toggle_claude(window, cx)
            }))
            .on_action(
                cx.listener(|this, _: &launchpad::ToggleClaude, window, cx| {
                    this.toggle_claude_icon(window, cx)
                }),
            )
            .on_action(cx.listener(|this, _: &agents::OpenSettings, window, cx| {
                crate::frame::settings_view::open(
                    this,
                    crate::frame::settings_view::Section::Agents,
                    window,
                    cx,
                )
            }))
            .on_action(cx.listener(|this, _: &agents::CheckAgain, _, cx| {
                this.claude.update(cx, |store, cx| store.check(cx))
            }));
        if !agents::enabled(cx) {
            return root;
        }
        root.on_action(cx.listener(|this, _: &agents::NewSession, window, cx| {
            this.new_claude_session(window, cx)
        }))
        .on_action(
            cx.listener(|this, action: &agents::NewSessionWithAgent, window, cx| {
                this.new_agent_session(&action.0, window, cx)
            }),
        )
        .on_action(
            cx.listener(|this, _: &agents::SignIn, window, cx| this.claude_sign_in(window, cx)),
        )
        .on_action(
            cx.listener(|this, _: &agents::AddSelectionToClaude, window, cx| {
                this.add_selection_to_claude(window, cx)
            }),
        )
        .on_action(
            cx.listener(|this, action: &agents::ShowSession, window, cx| {
                this.show_claude_session(action.0, window, cx)
            }),
        )
        .on_action(
            cx.listener(|this, action: &agents::TypeInTerminal, window, cx| {
                this.type_in_terminal(action.0.clone(), false, window, cx)
            }),
        )
        .on_action(cx.listener(|this, _: &agents::ResumeSession, window, cx| {
            this.open_claude_history(None, window, cx)
        }))
        .map(|root| super::agent_actions::editor_actions(root, cx))
        .on_action(
            cx.listener(|_, action: &agents::ShowExitDetails, window, cx| {
                // The answer doesn't matter: the dialog only shows the output.
                drop(
                    Dialog::info(action.title.clone())
                        .details(action.output.clone())
                        .primary(tr("OK"))
                        .show(window, cx),
                );
            }),
        )
        .when(has_chat, |root| {
            root.on_action(cx.listener(|this, _: &agents::Interrupt, window, cx| {
                if let Some(chat) = this.current_claude_chat(window, cx) {
                    let session = chat.read(cx).session().clone();
                    session.update(cx, |session, cx| session.interrupt(cx));
                }
            }))
            .on_action(cx.listener(|this, _: &agents::OpenInTerminal, window, cx| {
                this.open_claude_in_terminal(window, cx)
            }))
            .on_action(cx.listener(|this, _: &agents::RenameSession, window, cx| {
                this.rename_claude_session(window, cx)
            }))
            .on_action(cx.listener(|this, _: &agents::CloseSession, window, cx| {
                if let Some(chat) = this.current_claude_chat(window, cx) {
                    this.close_claude_chat(chat, window, cx)
                }
            }))
            .map(|root| Self::chat_tab_actions(root, cx))
        })
    }

    /// The current chat's place among the tabs and in the console: its tab's menu.
    fn chat_tab_actions(root: gpui::Div, cx: &mut Context<Self>) -> gpui::Div {
        root.on_action(cx.listener(
            |this, action: &agents::actions::MoveChatToFolder, window, cx| {
                this.move_chat_to_folder(action.0.as_deref(), window, cx)
            },
        ))
        .on_action(
            cx.listener(|this, _: &agents::actions::CloseOtherChats, window, cx| {
                this.close_other_chats(window, cx)
            }),
        )
        .on_action(
            cx.listener(|this, _: &agents::actions::ShowInConsole, window, cx| {
                this.show_in_console(window, cx)
            }),
        )
    }

    /// Every chat of the window: the editor's tabs of sessions.
    pub(crate) fn claude_chats(&self, _cx: &App) -> Vec<Entity<AgentChat>> {
        self.tabs
            .iter()
            .filter_map(|tab| tab.item.claude().cloned())
            .collect()
    }

    /// The chat of a session: its editor tab, if open.
    pub(super) fn claude_chat(
        &self,
        session: &Entity<crate::agents::session::AgentSession>,
        cx: &App,
    ) -> Option<Entity<AgentChat>> {
        self.claude_chats(cx)
            .into_iter()
            .find(|chat| chat.read(cx).session() == session)
    }

    /// The chat the session actions act on: the one with the focus; else the active tab's.
    pub(super) fn current_claude_chat(
        &self,
        window: &Window,
        cx: &App,
    ) -> Option<Entity<AgentChat>> {
        let in_tabs = self.tabs.iter().filter_map(|tab| tab.item.claude());
        if let Some(chat) = in_tabs
            .clone()
            .find(|chat| chat.read(cx).contains_focus(window, cx))
        {
            return Some(chat.clone());
        }
        match self.active_item() {
            Some(TabItem::Agent(chat)) => Some(chat),
            _ => None,
        }
    }

    /// The chat is on the screen, in any of the areas, and the window is active: no notification
    /// about it is needed.
    /// Behind the start page or Automations it isn't on the screen.
    fn claude_chat_in_sight(&self, chat: &Entity<AgentChat>, window: &Window, cx: &App) -> bool {
        let _ = cx;
        let drawn = |tab: &Tab| {
            tab.item.claude() == Some(chat) && self.areas.in_view(tab.area, tab.item.entity_id())
        };
        window.is_window_active() && !self.covered() && self.tabs.iter().any(drawn)
    }

    /// Whether the session's chat is on the screen (a session without a tab never is).
    fn claude_session_in_sight(
        &self,
        session: &Entity<crate::agents::session::AgentSession>,
        window: &Window,
        cx: &App,
    ) -> bool {
        self.claude_chat(session, cx)
            .is_some_and(|chat| self.claude_chat_in_sight(&chat, window, cx))
    }

    /// ⌘Esc (part «Пульт Claude»): from the console — back to the last chat (else the editor);
    /// from anywhere else the console comes with the focus.
    fn toggle_claude(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.uncover(window, cx);
        if self.left.console_open() && self.claude_console.read(cx).contains_focus(window, cx) {
            return self.back_from_console(window, cx);
        }
        self.show_console(window, cx);
    }

    /// The launchpad's Claude icon: the console shows, or goes when shown.
    fn toggle_claude_icon(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // Behind Automations: the console comes into sight as it was.
        if self.uncover(window, cx) && self.left.console_open() {
            return self.show_console(window, cx);
        }
        if self.left.console_open() {
            self.left.forget_before_console();
            self.hide_console(window, cx);
        } else {
            self.show_console(window, cx);
        }
    }

    /// The console in the left island, in place of the tree or the commit window, with the focus.
    pub(super) fn show_console(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.uncover(window, cx);
        if self.left.show_console() {
            self.claude.update(cx, |store, cx| {
                store.refresh_saved(cx);
                store.refresh_limits_if_stale(cx);
            });
        }
        let active_chat_session = match self.active_item() {
            Some(TabItem::Agent(chat)) => Some(chat.read(cx).session().entity_id()),
            _ => None,
        };
        self.claude_console.update(cx, |console, cx| {
            if let Some(session) = active_chat_session {
                console.select_live_session(session, cx);
            }
            console.focus(window, cx);
        });
        cx.notify();
    }

    /// The console goes; the tree or the commit window it replaced comes back.
    pub(super) fn hide_console(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let focused = self.claude_console.read(cx).contains_focus(window, cx);
        self.left
            .hide_console(self.file_tree.is_some(), self.commit_panel.is_some());
        if focused {
            self.focus_active(window, cx);
        }
        self.revealed = None;
        self.reveal_active(cx);
        cx.notify();
    }

    /// ⌘Esc in the console: the chat whose tab was last active, else the editor.
    fn back_from_console(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let last = self
            .claude_last_chat
            .as_ref()
            .and_then(WeakEntity::upgrade)
            .and_then(|chat| {
                self.tabs
                    .iter()
                    .position(|tab| tab.item.claude() == Some(&chat))
            });
        match last {
            Some(index) => self.enter_chat_tab(index, window, cx),
            None => self.focus_active(window, cx),
        }
    }

    /// A chat's tab comes forward with the focus in its message field.
    fn enter_chat_tab(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.remember_claude_return();
        self.activate(index, window, cx);
        if let Some(TabItem::Agent(chat)) = self.active_item() {
            chat.read(cx).focus_composer(window, cx);
        }
    }

    /// The tab to go back to from a chat's tab: the active one, unless it is a chat itself.
    pub(super) fn remember_claude_return(&mut self) {
        if let Some(item) = self.active_item().filter(|item| item.claude().is_none()) {
            self.claude_return = Some(item);
        }
    }

    /// "+", "New Session": a session in a new tab; while no agent is ready, the console says why.
    pub(super) fn new_claude_session(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let started = self.claude.update(cx, |store, cx| store.new_session(cx));
        if started.is_none() {
            self.show_console(window, cx);
        }
    }

    /// Starts a new draft session for a specific agent ID (`"claude"`, `"gemini"`, …).
    pub(super) fn new_agent_session(
        &mut self,
        agent_id: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let started = self.claude.update(cx, |store, cx| {
            store.new_session_for(Some(agent_id), None, cx)
        });
        if started.is_none() {
            self.show_console(window, cx);
        }
    }

    /// A notification's "Show", the status bar: the session's tab (opened when it has none).
    pub(super) fn show_claude_session(
        &mut self,
        id: EntityId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let store = self.claude.read(cx);
        let Some(session) = store.session(id).cloned() else {
            // Closed since: it opens again.
            if let Some(saved) = store.closed_session(id) {
                window.activate_window();
                self.open_session_ref(&SessionRef::Saved(saved), window, cx);
            }
            return;
        };
        window.activate_window();
        let chat = self.open_claude_session(&session, window, cx);
        chat.update(cx, |chat, cx| chat.show_waiting(window, cx));
    }

    /// A live session's chat in its tab, brought forward with the focus in the message field: a
    /// session without a tab (closed while it worked, or just added) gets one next to the active
    /// tab.
    pub(super) fn open_claude_session(
        &mut self,
        session: &Entity<crate::agents::session::AgentSession>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<AgentChat> {
        if let Some(chat) = self.claude_chat(session, cx)
            && let Some(index) = self
                .tabs
                .iter()
                .position(|tab| tab.item.claude() == Some(&chat))
        {
            self.enter_chat_tab(index, window, cx);
            return chat;
        }
        let chat = self.new_claude_chat(session, window, cx);
        self.remember_claude_return();
        let subscriptions = vec![cx.observe(&chat, |_, _, cx| cx.notify())];
        self.insert_tab(
            TabItem::Agent(chat.clone()),
            subscriptions,
            None,
            window,
            cx,
        );
        chat.read(cx).focus_composer(window, cx);
        self.update_claude_context(cx);
        self.save_claude_sessions(cx);
        chat
    }

    /// The console's Open: a live session's tab; a saved one (unloaded, from the history) is
    /// resumed into a new tab, or the open one comes forward.
    pub(super) fn open_session_ref(
        &mut self,
        target: &SessionRef,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match target {
            SessionRef::Live(session) => {
                self.open_claude_session(session, window, cx);
            }
            SessionRef::Saved(saved) => {
                let open = self
                    .claude
                    .read(cx)
                    .sessions()
                    .iter()
                    .find(|session| session.read(cx).session_id() == Some(saved.id.as_str()))
                    .cloned();
                match open {
                    Some(session) => {
                        self.open_claude_session(&session, window, cx);
                    }
                    // A new one comes into sight in a tab by itself
                    // ([`AgentStoreEvent::SessionAdded`]).
                    None => {
                        let resumed = self.claude.update(cx, |store, cx| store.resume(saved, cx));
                        if resumed.is_none() {
                            self.show_console(window, cx);
                        }
                    }
                }
            }
        }
    }

    /// The live session a console action acts on: a saved one is resumed first (into a tab).
    pub(super) fn live_session_of(
        &mut self,
        target: &SessionRef,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Entity<crate::agents::session::AgentSession>> {
        match target {
            SessionRef::Live(session) => Some(session.clone()),
            SessionRef::Saved(saved) => {
                let session = self.claude.update(cx, |store, cx| store.resume(saved, cx));
                if session.is_none() {
                    self.show_console(window, cx);
                }
                session
            }
        }
    }

    pub(super) fn on_claude_event(
        &mut self,
        _: &Entity<AgentStore>,
        event: &AgentStoreEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // `Break`: a card with nothing to ask, a session in sight — nothing to save.
        let flow = match event {
            AgentStoreEvent::SessionAdded(session) => {
                self.on_session_added(session, window, cx);
                ControlFlow::Continue(())
            }
            AgentStoreEvent::SessionRemoved(session) => {
                self.on_session_removed(session, window, cx);
                ControlFlow::Continue(())
            }
            AgentStoreEvent::Attention { session, request } => {
                self.on_session_attention(session, request, window, cx)
            }
            AgentStoreEvent::Resolved { session, request } => {
                self.on_session_resolved(session, request, cx);
                ControlFlow::Continue(())
            }
            AgentStoreEvent::Finished { session, is_error } => {
                self.finish_board_updates(session, *is_error, cx);
                self.on_session_finished(session, *is_error, window, cx)
            }
            AgentStoreEvent::Failed {
                session,
                code,
                stderr,
            } => self.on_session_failed(session, *code, stderr, window, cx),
            AgentStoreEvent::FilesChanged(paths) => {
                self.sync_documents(Some(paths.clone()), cx);
                ControlFlow::Continue(())
            }
            AgentStoreEvent::Changed => {
                cx.notify();
                ControlFlow::Continue(())
            }
            AgentStoreEvent::ToolCall {
                session,
                request,
                tool,
                input,
            } => {
                self.on_tool_call(session, request, tool, input, window, cx);
                ControlFlow::Continue(())
            }
            AgentStoreEvent::EditHook {
                session,
                request,
                path,
            } => {
                self.on_edit_hook(session, request, path, cx);
                ControlFlow::Continue(())
            }
            AgentStoreEvent::SessionRestored {
                session,
                place: _,
                active,
            } => {
                self.restore_claude_chat(session, *active, window, cx);
                ControlFlow::Continue(())
            }
        };
        if flow.is_continue() {
            // Sessions came, went or got their ids: the next start reopens them.
            self.save_claude_sessions(cx);
        }
    }

    /// A session started or resumed: its chat, the mention waiting for it, the keyboard back to
    /// the console if a click there started it.
    fn on_session_added(
        &mut self,
        session: &Entity<AgentSession>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self
            .run
            .quiet_chat
            .take_if(|id| *id == session.entity_id())
            .is_some()
        {
            // A failed test started it: the user stays with the tests, the keyboard as well.
            let focused = window.focused(cx);
            self.restore_claude_chat(session, false, window, cx);
            if let Some(focused) = focused {
                window.focus(&focused);
            }
            return;
        }
        let chat = self.open_claude_session(session, window, cx);
        if let Some(mention) = self.claude_pending_mention.take() {
            chat.update(cx, |chat, cx| chat.insert(&mention, window, cx));
        }
        if std::mem::take(&mut self.claude_keep_console_focus) {
            self.refocus_console(window, cx);
        }
    }

    /// A session ended: its cards and its chat go.
    fn on_session_removed(
        &mut self,
        session: &Entity<AgentSession>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.debug.debugger.update(cx, |debugger, cx| {
            debugger.agent_left(session.entity_id(), cx)
        });
        self.forget_claude_notifications(session.entity_id(), cx);
        let chat = self
            .claude_chats(cx)
            .into_iter()
            .find(|chat| chat.read(cx).session() == session);
        if let Some(chat) = chat {
            self.claude_chat_subscriptions
                .retain(|(known, _)| *known != chat);
            if let Some(index) = self
                .tabs
                .iter()
                .position(|tab| tab.item.claude() == Some(&chat))
            {
                self.remove_tab_at(index, window, cx);
            }
        }
    }

    /// A session asks (a permission, a question, a plan): an edit's diff tab, and a card unless the
    /// chat is in sight. `Break` — nothing to ask about, or the chat is in sight.
    fn on_session_attention(
        &mut self,
        session: &Entity<AgentSession>,
        request: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> ControlFlow<()> {
        let Some(pending) = session.read(cx).model().pending(request).cloned() else {
            return ControlFlow::Break(());
        };
        let is_edit = matches!(pending.kind, flux_agent::PendingKind::Edit(_));
        if is_edit && crate::base::settings::claude(cx).diff_tabs {
            self.open_proposal_diff(session.clone(), request.to_owned(), false, window, cx);
        }
        // A session without a tab (closed while it worked) asks too.
        if self.claude_session_in_sight(session, window, cx) {
            return ControlFlow::Break(());
        }
        let title = session.read(cx).title();
        let body = match &pending.kind {
            flux_agent::PendingKind::Questions(questions) => questions
                .first()
                .map(|question| question.question.clone())
                .unwrap_or_default(),
            flux_agent::PendingKind::Plan { .. } => String::new(),
            _ => match &pending.description {
                Some(about) if *about != pending.display_name => {
                    format!("{}: {about}", pending.display_name)
                }
                _ => pending.display_name.clone(),
            },
        };
        let body = if body.is_empty() {
            title.to_string()
        } else {
            format!("{title} · {body}")
        };
        // A plugin's card (API 0.5) names what it asks: "Reply in «Backend · team»".
        let card_title = session
            .read(cx)
            .plugin_tools()
            .card(&pending.id)
            .map(|(_, card)| card.title.clone())
            .filter(|title| !title.trim().is_empty());
        let agent_name = session.read(cx).descriptor().name.clone();
        let (heading, body) = match card_title {
            Some(card_title) => {
                let body = match &pending.description {
                    Some(description) => format!("{title} · {description}"),
                    None => title.to_string(),
                };
                (SharedString::from(card_title), body)
            }
            None => (
                agents::attention_title_for(&agent_name, &pending.kind).into(),
                body,
            ),
        };
        let mut notification = Notification::info(heading)
            .body(body)
            .action(tr("Open chat"), agents::ShowSession(session.entity_id()))
            .action(tr("Configure"), agents::OpenSettings)
            .group(NotificationGroup::Agents);
        // Claude waits until the user answers: the card waits too.
        notification.sticky = true;
        let id = self
            .notification_center
            .update(cx, |center, cx| center.notify(notification, cx));
        self.claude_attention
            .insert((session.entity_id(), request.to_owned()), id);
        ControlFlow::Continue(())
    }

    /// The question was answered: its card expires.
    fn on_session_resolved(
        &mut self,
        session: &Entity<AgentSession>,
        request: &str,
        cx: &mut Context<Self>,
    ) {
        if let Some(id) = self
            .claude_attention
            .remove(&(session.entity_id(), request.to_owned()))
        {
            self.notification_center
                .update(cx, |center, cx| center.expire(id, cx));
        }
    }

    /// A turn finished: the errors in the files it edited, and a card unless the chat is in sight
    /// (then it is seen). `Break` — the chat is in sight.
    fn on_session_finished(
        &mut self,
        session: &Entity<AgentSession>,
        is_error: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> ControlFlow<()> {
        // Attach LSP error count for files edited during the finished turn.
        let changed: Vec<PathBuf> = {
            let s = session.read(cx);
            s.model()
                .entries
                .iter()
                .rev()
                .find(|e| matches!(e.kind, flux_agent::EntryKind::TurnEnd(_)))
                .map(|e| {
                    s.model()
                        .turn_changes(e.id)
                        .into_iter()
                        .map(|c| c.path)
                        .collect()
                })
                .unwrap_or_default()
        };
        if !changed.is_empty()
            && let Some(errors) = super::agent_tools::count_errors_in_files(self, &changed, cx)
        {
            session.update(cx, |s, cx| s.set_last_turn_lsp_errors(errors, cx));
        }
        if self.claude_session_in_sight(session, window, cx) {
            let id = session.entity_id();
            self.claude.update(cx, |store, cx| store.mark_seen(id, cx));
            return ControlFlow::Break(());
        }
        // The user stopped it: nothing to tell.
        if !is_error && agents::last_turn_stopped(session, cx) {
            return ControlFlow::Continue(());
        }
        let (title, agent_name) = {
            let s = session.read(cx);
            (s.title(), s.descriptor().name.clone())
        };
        let notification = if is_error {
            Notification::warning(trf(
                "{0} stopped with an error: {1}",
                &[&agent_name, &title],
            ))
            .transient()
        } else {
            Notification::success(trf("{0} finished: {1}", &[&agent_name, &title]))
        }
        .action(tr("Open chat"), agents::ShowSession(session.entity_id()))
        .group(NotificationGroup::Agents);
        self.notify(notification, cx);
        ControlFlow::Continue(())
    }

    /// The agent's process stopped: a card unless the chat is in sight. `Break` — it is in sight.
    fn on_session_failed(
        &mut self,
        session: &Entity<AgentSession>,
        code: Option<i32>,
        stderr: &[String],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> ControlFlow<()> {
        if self.claude_session_in_sight(session, window, cx) {
            return ControlFlow::Break(());
        }
        let (session_title, agent_name) = {
            let s = session.read(cx);
            (s.title(), s.descriptor().name.clone())
        };
        let title = trf("{0} stopped: {1}", &[&agent_name, &session_title]);
        let body = stderr.last().cloned().unwrap_or_else(|| match code {
            Some(code) => trf("The process exited with code {0}.", &[&code]),
            None => tr("The process ended unexpectedly.").to_string(),
        });
        let mut notification = Notification::error(title.clone())
            .body(body)
            .group(NotificationGroup::Agents);
        if stderr.len() > 1 {
            notification = notification.action(
                tr("Details"),
                agents::ShowExitDetails {
                    title,
                    output: stderr.join("\n"),
                },
            );
        }
        notification =
            notification.action(tr("Open chat"), agents::ShowSession(session.entity_id()));
        self.notify(notification, cx);
        ControlFlow::Continue(())
    }

    /// A tool of Flux called by the agent: its answer goes back when ready.
    fn on_tool_call(
        &mut self,
        session: &Entity<AgentSession>,
        request: &str,
        tool: &str,
        input: &serde_json::Value,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let caller = session.entity_id();
        let output = super::agent_tools::call(self, caller, request, tool, input, window, cx);
        let session = session.downgrade();
        let request = request.to_owned();
        cx.spawn(async move |_, cx| {
            let output = output.await;
            session
                .update(cx, |session, cx| session.answer_tool(&request, output, cx))
                .ok();
        })
        .detach();
    }

    /// The agent edited a file: the problems the language server finds go back to it.
    fn on_edit_hook(
        &mut self,
        session: &Entity<AgentSession>,
        request: &str,
        path: &Path,
        cx: &mut Context<Self>,
    ) {
        let problems = super::agent_tools::after_edit(self, path, cx);
        let session = session.downgrade();
        let request = request.to_owned();
        cx.spawn(async move |_, cx| {
            let problems = problems.await;
            session
                .update(cx, |session, cx| {
                    session.answer_edit_hook(&request, problems, cx)
                })
                .ok();
        })
        .detach();
    }

    /// The chat of a session of the window, subscribed to.
    pub(super) fn new_claude_chat(
        &mut self,
        session: &Entity<crate::agents::session::AgentSession>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<AgentChat> {
        let chat =
            cx.new(|cx| AgentChat::new(session.clone(), window, cx).with_mailbox(&self.claude, cx));
        self.bind_board(&chat, cx);
        let subscription = cx.subscribe_in(&chat, window, Self::on_claude_chat_event);
        self.claude_chat_subscriptions
            .push((chat.clone(), subscription));
        chat
    }

    /// A session open when the project last closed: its chat goes back to its editor tab without
    /// coming into sight (it starts its process once it is shown).
    fn restore_claude_chat(
        &mut self,
        session: &Entity<crate::agents::session::AgentSession>,
        active: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let chat = self.new_claude_chat(session, window, cx);
        let subscriptions = vec![cx.observe(&chat, |_, _, cx| cx.notify())];
        let item = TabItem::Agent(chat);
        // The only tab is shown at once; otherwise the active tab of a context coming back
        // (part 10.3). A chat whose history loads for seconds (ChatGPT) may come after the user
        // opened Automations: they stay.
        let first = self.tabs.is_empty();
        // Back to the area it stood in, in sight there as it was; the keyboard stays where it is.
        let place = session
            .read(cx)
            .session_id()
            .and_then(|id| self.areas.take_chat(id));
        let area = place.as_ref().map(|place| place.area).unwrap_or_default();
        let pinned = place.as_ref().is_some_and(|place| place.pinned);
        if place.is_some_and(|place| place.shown) && area != self.areas.focused() {
            self.areas.show(area, item.entity_id());
        }
        self.tabs.push(Tab {
            item,
            area,
            pinned,
            _subscriptions: subscriptions,
        });
        let index = self.pins_first(Some(self.tabs.len() - 1));
        if first {
            self.notice = None;
        }
        if let Some(index) = index.filter(|_| first || active) {
            self.activate_unless_covered(index, window, cx);
        }
        self.update_claude_context(cx);
        cx.notify();
    }

    /// The window's open sessions of the project — the chats in the editor's tabs — for the next
    /// start (Settings → Claude Code → "Reopen sessions with the project"); written only when they
    /// changed. The console keeps the rest of "Now" itself.
    pub(super) fn save_claude_sessions(&mut self, cx: &mut Context<Self>) {
        use crate::agents::history::{OpenSessions, SessionPlace};
        let Some(root) = self.claude.read(cx).root().map(Path::to_path_buf) else {
            return;
        };
        // A session of another project (the root changed while it ran) or a background automation
        // session isn't persisted into the project's interactive tabs.
        let id_of = |chat: &Entity<AgentChat>, cx: &App| {
            let session = chat.read(cx).session().read(cx);
            (!session.is_flow() && self.claude.read(cx).session_in_project(session, &root))
                .then(|| session.session_id().map(str::to_string))
                .flatten()
        };
        let mut open = OpenSessions::default();
        for chat in self.tabs.iter().filter_map(|tab| tab.item.claude()) {
            if let Some(id) = id_of(chat, cx) {
                let agent_id = chat
                    .read(cx)
                    .session()
                    .read(cx)
                    .agent_id()
                    .as_str()
                    .to_string();
                open.agents.insert(id.clone(), agent_id);
                open.sessions.push((id, SessionPlace::Editor));
            }
        }
        self.claude.update(cx, |store, _| store.persist(open));
    }

    /// A session goes: the cards that ask about it expire.
    fn forget_claude_notifications(&mut self, session: EntityId, cx: &mut Context<Self>) {
        let ids: Vec<_> = self
            .claude_attention
            .iter()
            .filter(|((owner, _), _)| *owner == session)
            .map(|(key, id)| (key.clone(), *id))
            .collect();
        for (key, id) in ids {
            self.claude_attention.remove(&key);
            self.notification_center
                .update(cx, |center, cx| center.expire(id, cx));
        }
    }

    fn on_claude_chat_event(
        &mut self,
        chat: &Entity<AgentChat>,
        event: &AgentChatEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            AgentChatEvent::OpenSession(target) => self.open_session_ref(target, window, cx),
            AgentChatEvent::OpenProposal(request) => {
                let session = chat.read(cx).session().clone();
                self.open_proposal_diff(session, request.clone(), true, window, cx);
            }
            AgentChatEvent::OpenLocation(location) => {
                self.open_location(location.clone(), true, window, cx)
            }
            AgentChatEvent::PreviewImages { pictures, index } => {
                super::media::open_image_popup(self, pictures.clone(), *index, window, cx)
            }
            AgentChatEvent::OpenImage(source) => self.open_image(source.clone(), true, window, cx),
            AgentChatEvent::ReviewTurn { turn, path } => {
                self.open_turn_review(chat, *turn, path.clone(), window, cx)
            }
            AgentChatEvent::OpenCompare { path, left, right } => {
                let repo = self.git.read(cx).repo_index(path).unwrap_or(0);
                self.open_compare(path.clone(), repo, left.clone(), right.clone(), window, cx)
            }
            AgentChatEvent::Notify(notification) => self.notify(
                notification
                    .clone()
                    .group(crate::base::notification_center::NotificationGroup::Agents),
                cx,
            ),
            AgentChatEvent::OpenCleanChat => self.open_clean_chat(chat, cx),
            AgentChatEvent::SwitchAgent(agent_id) => {
                let session = chat.read(cx).session().clone();
                let switched = self.claude.update(cx, |store, cx| {
                    store.switch_draft_agent(&session, agent_id, cx)
                });
                if switched {
                    cx.notify();
                }
            }
        }
    }

    /// The sessions of the window and the console.
    pub(super) fn claude_subscriptions(
        claude: &Entity<AgentStore>,
        claude_console: &Entity<AgentConsole>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<Subscription> {
        vec![
            cx.observe(claude_console, |_, _, cx| cx.notify()),
            cx.subscribe_in(claude, window, Self::on_claude_event),
            cx.subscribe_in(claude_console, window, Self::on_claude_console_event),
        ]
    }
}
