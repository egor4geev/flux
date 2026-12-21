use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use flux_agent::AgentFactory;
use gpui::{App, EntityId, Subscription, Task};

use crate::agents::model::store::{ClaudeStoreEvent, CommitAgents, enabled};
use crate::git::api::{AgentChangedFile, AgentChangelist, AgentSessionState, CommitAgentSource};

impl CommitAgentSource for CommitAgents {
    fn subscribe(&self, on_change: Box<dyn Fn(&mut App)>, cx: &mut App) -> Subscription {
        cx.subscribe(
            &self.0,
            move |_, event: &ClaudeStoreEvent, cx| match event {
                ClaudeStoreEvent::SessionAdded(_)
                | ClaudeStoreEvent::SessionRemoved(_)
                | ClaudeStoreEvent::FilesChanged(_)
                | ClaudeStoreEvent::Changed => on_change(cx),
                _ => {}
            },
        )
    }

    fn changelists(&self, cx: &App) -> Vec<AgentChangelist> {
        if !enabled(cx) {
            return Vec::new();
        }
        self.0
            .read(cx)
            .sessions()
            .iter()
            .filter_map(|session| {
                let model = session.read(cx);
                let files: Vec<AgentChangedFile> = model
                    .model()
                    .changed_files
                    .iter()
                    .map(|file| AgentChangedFile {
                        path: file.path.clone(),
                        changed_at: file.changed_at,
                    })
                    .collect();
                (!files.is_empty()).then(|| AgentChangelist {
                    session: session.entity_id(),
                    agent_id: model.descriptor().id.to_string(),
                    agent_name: model.descriptor().name.clone(),
                    title: model.title().to_string(),
                    files,
                })
            })
            .collect()
    }

    fn alive_sessions(&self, cx: &App) -> HashSet<EntityId> {
        self.0
            .read(cx)
            .sessions()
            .iter()
            .map(|session| session.entity_id())
            .collect()
    }

    fn session_state(&self, session: EntityId, cx: &App) -> Option<AgentSessionState> {
        let session = self.0.read(cx).session(session)?.read(cx);
        Some(if session.is_loading() {
            AgentSessionState::Loading
        } else if session.is_started() {
            AgentSessionState::Started
        } else {
            AgentSessionState::Stopped
        })
    }

    fn read_next_unread_chat(&self, cx: &mut App) -> Option<Task<()>> {
        let session = self
            .0
            .read(cx)
            .sessions()
            .iter()
            .find(|session| session.read(cx).never_read())
            .cloned()?;
        Some(session.update(cx, |session, cx| session.read_for_lists(cx)))
    }

    fn forget_changed_files(&self, session: EntityId, paths: &[PathBuf], cx: &mut App) {
        if let Some(session) = self.0.read(cx).session(session).cloned() {
            session.update(cx, |session, cx| session.forget_changed_files(paths, cx));
        }
    }

    fn original_text(&self, session: EntityId, path: &Path, cx: &App) -> Option<Option<Arc<str>>> {
        let session = self.0.read(cx).session(session)?.read(cx);
        let file = session.model().changed_file(path)?;
        Some(file.original.as_deref().map(Arc::from))
    }

    fn is_ready(&self, cx: &App) -> bool {
        self.0.read(cx).is_ready(cx)
    }

    fn factory(&self, cx: &App) -> Arc<dyn AgentFactory> {
        self.0.read(cx).factory().clone()
    }
}
