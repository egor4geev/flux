use flux_agent::SavedSession;
use gpui::{App, Entity, EntityId};

use crate::api::SessionEvent;
use crate::history::{self, ConsoleState};
use crate::model::store::{AgentStore, ConsoleItem};
use crate::session::AgentSession;

impl AgentStore {
    /// The session is closed: it leaves "Now", its question for the system goes.
    pub(in crate::model::store) fn note_closed(
        &mut self,
        session: &Entity<AgentSession>,
        cx: &App,
    ) {
        if let Some(id) = session.read(cx).session_id() {
            self.console_ids.retain(|known| known != id);
            self.closed.insert(session.entity_id(), id.to_string());
        }
        crate::system_notify::withdraw(session.entity_id());
    }

    /// The saved session of a chat that was closed: its notification leads there.
    pub fn closed_session(&self, session: EntityId) -> Option<SavedSession> {
        let id = self.closed.get(&session)?;
        let saved = self.saved.as_deref().unwrap_or_default();
        let listed = || saved.iter().find(|saved| &saved.id == id);
        self.placeholders.get(id).or_else(listed).cloned()
    }

    /// The root's console as it was: "Now" (unloaded until opened), the archive, folders, and
    /// persistent subagent parent links.
    pub(in crate::model::store) fn load_console(&mut self) {
        self.console_ids.clear();
        self.archived.clear();
        self.console_agents.clear();
        self.placeholders.clear();
        self.folders.load_from(&ConsoleState::default());
        self.saved_console = None;
        let Some(root) = &self.root else {
            return;
        };
        let state = history::load_console(root);
        self.console_ids = state.now.clone();
        self.archived = state.archived.clone();
        self.console_agents = state.agents.clone();
        self.mailboxes.receipts.clone_from(&state.receipts);
        self.folders.load_from(&state);
        self.saved_console = Some(state);
    }

    /// Writes the root's console when it changed: "Now" (the sessions of this root that have an
    /// id), the archive, folders, and persistent subagent parent links.
    pub(in crate::model::store) fn persist_console(&mut self, cx: &App) {
        let Some(root) = self.root.clone() else {
            return;
        };
        if self.saved_console.is_none() {
            return;
        }
        let mut now: Vec<String> = Vec::new();
        let mut agents = self.console_agents.clone();
        for item in self.console(cx) {
            let entry = match &item {
                ConsoleItem::Live(session) => {
                    let session = session.read(cx);
                    if !self.session_in_project(session, &root) {
                        continue;
                    }
                    session
                        .session_id()
                        .map(|id| (id.to_string(), session.agent_id().as_str().to_string()))
                }
                ConsoleItem::Unloaded(saved) => {
                    Some((saved.id.clone(), saved.agent_id.as_str().to_string()))
                }
            };
            if let Some((id, agent_id)) = entry {
                agents.insert(id.clone(), agent_id);
                if !now.contains(&id) {
                    now.push(id);
                }
            }
        }
        // Unloaded ones whose transcript isn't listed yet stay.
        for id in &self.console_ids {
            if !now.contains(id) && !self.archived.contains(id) {
                now.push(id.clone());
            }
        }
        agents.retain(|id, _| now.contains(id) || self.archived.contains(id));
        self.console_agents = agents.clone();
        let mut state = ConsoleState {
            now,
            archived: self.archived.clone(),
            agents,
            ..ConsoleState::default()
        };
        self.folders.write_to(&mut state);
        state.receipts = self
            .mailboxes
            .receipts
            .iter()
            .filter(|(id, _)| state.session_parents.contains_key(*id))
            .map(|(id, r)| (id.clone(), r.clone()))
            .collect();
        if self.saved_console.as_ref() == Some(&state) {
            return;
        }
        history::save_console(&root, &state);
        self.saved_console = Some(state);
    }

    /// Persists the console after a session event when a session got its id, a turn boundary
    /// happened, or draft folder/parent bindings promoted to persistent IDs.
    pub(in crate::model::store) fn maybe_persist_console(
        &mut self,
        event: &SessionEvent,
        bindings_changed: bool,
        cx: &App,
    ) {
        if bindings_changed
            || matches!(
                event,
                SessionEvent::Status | SessionEvent::Idle | SessionEvent::Title
            )
        {
            self.persist_console(cx);
        }
    }
}
