use std::collections::HashSet;
use std::time::{SystemTime, UNIX_EPOCH};

use flux_agent::ModeRole;
use gpui::{App, Context, Entity, EntityId};

use crate::api::AgentStoreEvent;
use crate::console::SessionRef;
use crate::history::{ChatFolder, ConsoleState};
use crate::model::store::{AgentStore, FolderState};
use crate::session::{AgentSession, SubagentPolicy};

impl FolderState {
    pub(in crate::model::store) fn load_from(&mut self, state: &ConsoleState) {
        self.folders = state.folders.clone();
        let valid: HashSet<&str> = self.folders.iter().map(|f| f.id.as_str()).collect();
        self.session_folders = state
            .session_folders
            .iter()
            .filter(|(sid, fid)| !sid.trim().is_empty() && valid.contains(fid.as_str()))
            .map(|(sid, fid)| (sid.clone(), fid.clone()))
            .collect();
        self.session_parents = state
            .session_parents
            .iter()
            .filter(|(child, parent)| {
                !child.trim().is_empty() && !parent.trim().is_empty() && child != parent
            })
            .map(|(child, parent)| (child.clone(), parent.clone()))
            .collect();
        self.subagents = state
            .subagents
            .iter()
            .filter(|(id, _)| self.session_parents.contains_key(*id))
            .map(|(id, saved)| (id.clone(), saved.clone()))
            .collect();
        self.draft_folders.clear();
        self.draft_parents.clear();
    }

    pub(in crate::model::store) fn write_to(&self, state: &mut ConsoleState) {
        state.subagents = self.subagents.clone();
        state.folders = self.folders.clone();
        state.session_folders = self.session_folders.clone();
        state.session_parents = self.session_parents.clone();
    }

    pub(in crate::model::store) fn folders(&self) -> &[ChatFolder] {
        &self.folders
    }

    pub(in crate::model::store) fn folder(&self, id: &str) -> Option<&ChatFolder> {
        self.folders.iter().find(|folder| folder.id == id)
    }

    pub(in crate::model::store) fn create_folder(&mut self, name: &str) -> Option<ChatFolder> {
        let name = name.trim();
        if name.is_empty() {
            return None;
        }
        let timestamp_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(0);
        let id = loop {
            self.next_folder_seq = self.next_folder_seq.wrapping_add(1);
            let candidate = format!("folder-{timestamp_ms}-{}", self.next_folder_seq);
            if !self.folders.iter().any(|folder| folder.id == candidate) {
                break candidate;
            }
        };
        let folder = ChatFolder {
            id,
            name: name.to_string(),
            collapsed: false,
        };
        self.folders.push(folder.clone());
        Some(folder)
    }

    pub(in crate::model::store) fn rename_folder(&mut self, folder_id: &str, name: &str) -> bool {
        let name = name.trim();
        if name.is_empty() {
            return false;
        }
        let Some(folder) = self.folders.iter_mut().find(|f| f.id == folder_id) else {
            return false;
        };
        if folder.name == name {
            return false;
        }
        folder.name = name.to_string();
        true
    }

    pub(in crate::model::store) fn delete_folder(&mut self, folder_id: &str) -> bool {
        let before = self.folders.len();
        self.folders.retain(|folder| folder.id != folder_id);
        if self.folders.len() == before {
            return false;
        }
        self.session_folders.retain(|_, fid| fid != folder_id);
        self.draft_folders.retain(|_, fid| fid != folder_id);
        true
    }

    pub(in crate::model::store) fn set_collapsed(
        &mut self,
        folder_id: &str,
        collapsed: bool,
    ) -> bool {
        let Some(folder) = self.folders.iter_mut().find(|f| f.id == folder_id) else {
            return false;
        };
        if folder.collapsed == collapsed {
            return false;
        }
        folder.collapsed = collapsed;
        true
    }

    pub(in crate::model::store) fn toggle_collapsed(&mut self, folder_id: &str) -> bool {
        let Some(folder) = self.folders.iter_mut().find(|f| f.id == folder_id) else {
            return false;
        };
        folder.collapsed = !folder.collapsed;
        true
    }

    pub(in crate::model::store) fn set_session_folder(
        &mut self,
        session_id: &str,
        folder_id: Option<&str>,
    ) -> bool {
        if session_id.trim().is_empty() {
            return false;
        }
        if let Some(fid) = folder_id
            && self.folder(fid).is_none()
        {
            return false;
        }
        let mut changed = match folder_id {
            Some(fid) => {
                if self.session_folders.get(session_id).map(String::as_str) == Some(fid) {
                    false
                } else {
                    self.session_folders
                        .insert(session_id.to_string(), fid.to_string());
                    true
                }
            }
            None => self.session_folders.remove(session_id).is_some(),
        };
        // Cascade to direct level-2 subagents so children stay in the same folder as their parent.
        let child_ids: Vec<String> = self
            .session_parents
            .iter()
            .filter(|(_, parent)| parent.as_str() == session_id)
            .map(|(child, _)| child.clone())
            .collect();
        for child_id in child_ids {
            match folder_id {
                Some(fid) => {
                    if self.session_folders.get(&child_id).map(String::as_str) != Some(fid) {
                        self.session_folders.insert(child_id, fid.to_string());
                        changed = true;
                    }
                }
                None => {
                    if self.session_folders.remove(&child_id).is_some() {
                        changed = true;
                    }
                }
            }
        }
        let draft_children: Vec<EntityId> = self
            .draft_parents
            .iter()
            .filter(|(_, parent)| parent.as_str() == session_id)
            .map(|(entity_id, _)| *entity_id)
            .collect();
        for entity_id in draft_children {
            match folder_id {
                Some(fid) => {
                    if self.draft_folders.get(&entity_id).map(String::as_str) != Some(fid) {
                        self.draft_folders.insert(entity_id, fid.to_string());
                        changed = true;
                    }
                }
                None => {
                    if self.draft_folders.remove(&entity_id).is_some() {
                        changed = true;
                    }
                }
            }
        }
        changed
    }

    pub(in crate::model::store) fn set_live_folder(
        &mut self,
        entity_id: EntityId,
        session_id: Option<&str>,
        folder_id: Option<&str>,
    ) -> bool {
        if let Some(fid) = folder_id
            && self.folder(fid).is_none()
        {
            return false;
        }
        if let Some(sid) = session_id.filter(|s| !s.trim().is_empty()) {
            let removed_draft = self.draft_folders.remove(&entity_id).is_some();
            let updated_session = self.set_session_folder(sid, folder_id);
            return removed_draft || updated_session;
        }
        match folder_id {
            Some(fid) => {
                if self.draft_folders.get(&entity_id).map(String::as_str) == Some(fid) {
                    false
                } else {
                    self.draft_folders.insert(entity_id, fid.to_string());
                    true
                }
            }
            None => self.draft_folders.remove(&entity_id).is_some(),
        }
    }

    pub(in crate::model::store) fn register_subagent(
        &mut self,
        child_entity_id: Option<EntityId>,
        child_session_id: Option<&str>,
        parent_session_id: &str,
    ) -> bool {
        if parent_session_id.trim().is_empty() {
            return false;
        }
        let child_sid = child_session_id.filter(|s| !s.trim().is_empty());
        if child_sid == Some(parent_session_id) {
            return false;
        }
        if child_sid.is_none() && child_entity_id.is_none() {
            return false;
        }
        let inherited_folder = self
            .folder_of_session(parent_session_id)
            .map(str::to_string);
        let mut changed = false;
        if let Some(sid) = child_sid {
            if let Some(eid) = child_entity_id {
                self.draft_parents.remove(&eid);
                if let Some(draft_folder) = self.draft_folders.remove(&eid)
                    && self.folder(&draft_folder).is_some()
                    && !self.session_folders.contains_key(sid)
                {
                    self.session_folders.insert(sid.to_string(), draft_folder);
                    changed = true;
                }
            }
            if self.session_parents.get(sid).map(String::as_str) != Some(parent_session_id) {
                self.session_parents
                    .insert(sid.to_string(), parent_session_id.to_string());
                changed = true;
            }
            if let Some(fid) = inherited_folder
                && self.session_folders.get(sid).map(String::as_str) != Some(fid.as_str())
            {
                self.session_folders.insert(sid.to_string(), fid);
                changed = true;
            }
        } else if let Some(eid) = child_entity_id {
            if self.draft_parents.get(&eid).map(String::as_str) != Some(parent_session_id) {
                self.draft_parents
                    .insert(eid, parent_session_id.to_string());
                changed = true;
            }
            if let Some(fid) = inherited_folder
                && self.draft_folders.get(&eid).map(String::as_str) != Some(fid.as_str())
            {
                self.draft_folders.insert(eid, fid);
                changed = true;
            }
        }
        changed
    }

    pub(in crate::model::store) fn bind_session_id(
        &mut self,
        entity_id: EntityId,
        session_id: &str,
    ) -> bool {
        if session_id.trim().is_empty() {
            return false;
        }
        let mut changed = false;
        if let Some(folder_id) = self.draft_folders.remove(&entity_id)
            && self.folder(&folder_id).is_some()
            && !self.session_folders.contains_key(session_id)
        {
            self.session_folders
                .insert(session_id.to_string(), folder_id);
            changed = true;
        }
        if let Some(parent_id) = self.draft_parents.remove(&entity_id)
            && parent_id != session_id
        {
            if self.session_parents.get(session_id).map(String::as_str) != Some(parent_id.as_str())
            {
                self.session_parents
                    .insert(session_id.to_string(), parent_id.clone());
                changed = true;
            }
            if !self.session_folders.contains_key(session_id)
                && let Some(parent_folder) = self.folder_of_session(&parent_id).map(str::to_string)
            {
                self.session_folders
                    .insert(session_id.to_string(), parent_folder);
                changed = true;
            }
        }
        changed
    }

    pub(in crate::model::store) fn forget_live_entity(&mut self, entity_id: EntityId) {
        self.draft_folders.remove(&entity_id);
        self.draft_parents.remove(&entity_id);
    }

    pub(in crate::model::store) fn forget_session(&mut self, session_id: &str) -> bool {
        let removed_subagent = self.subagents.remove(session_id).is_some();
        let removed_folder = self.session_folders.remove(session_id).is_some();
        let removed_parent = self.session_parents.remove(session_id).is_some();
        removed_subagent || removed_folder || removed_parent
    }

    pub(in crate::model::store) fn folder_of_session(&self, session_id: &str) -> Option<&str> {
        self.session_folders
            .get(session_id)
            .or_else(|| {
                self.session_parents
                    .get(session_id)
                    .and_then(|parent| self.session_folders.get(parent))
            })
            .map(String::as_str)
    }

    pub(in crate::model::store) fn folder_of_live(
        &self,
        entity_id: EntityId,
        session_id: Option<&str>,
    ) -> Option<&str> {
        if let Some(sid) = session_id
            && let Some(folder_id) = self.folder_of_session(sid)
        {
            return Some(folder_id);
        }
        if let Some(folder_id) = self.draft_folders.get(&entity_id) {
            return Some(folder_id.as_str());
        }
        self.draft_parents
            .get(&entity_id)
            .and_then(|parent_id| self.folder_of_session(parent_id))
    }

    pub(in crate::model::store) fn parent_of_session(&self, session_id: &str) -> Option<&str> {
        self.session_parents.get(session_id).map(String::as_str)
    }

    pub(in crate::model::store) fn parent_of_live(
        &self,
        entity_id: EntityId,
        session_id: Option<&str>,
    ) -> Option<&str> {
        if let Some(sid) = session_id
            && let Some(parent_id) = self.parent_of_session(sid)
        {
            return Some(parent_id);
        }
        self.draft_parents.get(&entity_id).map(String::as_str)
    }

    pub(in crate::model::store) fn children_of(&self, parent_session_id: &str) -> Vec<String> {
        self.session_parents
            .iter()
            .filter(|(_, parent)| parent.as_str() == parent_session_id)
            .map(|(child, _)| child.clone())
            .collect()
    }
}

impl AgentStore {
    pub fn folders(&self) -> &[ChatFolder] {
        self.folders.folders()
    }

    pub fn folder(&self, folder_id: &str) -> Option<&ChatFolder> {
        self.folders.folder(folder_id)
    }

    pub fn folder_of_session(&self, session_id: &str) -> Option<&str> {
        self.folders.folder_of_session(session_id)
    }

    pub fn folder_of_live(&self, session: &Entity<AgentSession>, cx: &App) -> Option<&str> {
        let sid = session.read(cx).session_id();
        self.folders.folder_of_live(session.entity_id(), sid)
    }

    pub fn folder_of_ref(&self, target: &SessionRef, cx: &App) -> Option<&str> {
        match target {
            SessionRef::Live(session) => self.folder_of_live(session, cx),
            SessionRef::Saved(saved) => self.folder_of_session(&saved.id),
        }
    }

    pub fn parent_of_session(&self, session_id: &str) -> Option<&str> {
        self.folders.parent_of_session(session_id)
    }

    pub fn parent_of_live(&self, session: &Entity<AgentSession>, cx: &App) -> Option<&str> {
        let sid = session.read(cx).session_id();
        self.folders.parent_of_live(session.entity_id(), sid)
    }

    pub fn children_of_session(&self, parent_session_id: &str) -> Vec<String> {
        self.folders.children_of(parent_session_id)
    }

    pub fn create_folder(
        &mut self,
        name: impl Into<String>,
        cx: &mut Context<Self>,
    ) -> Option<ChatFolder> {
        let name = name.into();
        let folder = self.folders.create_folder(&name)?;
        self.persist_console(cx);
        cx.emit(AgentStoreEvent::Changed);
        cx.notify();
        Some(folder)
    }

    pub fn rename_folder(
        &mut self,
        folder_id: &str,
        name: impl Into<String>,
        cx: &mut Context<Self>,
    ) -> bool {
        let name = name.into();
        if !self.folders.rename_folder(folder_id, &name) {
            return false;
        }
        self.persist_console(cx);
        cx.emit(AgentStoreEvent::Changed);
        cx.notify();
        true
    }

    pub fn delete_folder(&mut self, folder_id: &str, cx: &mut Context<Self>) -> bool {
        if !self.folders.delete_folder(folder_id) {
            return false;
        }
        self.persist_console(cx);
        cx.emit(AgentStoreEvent::Changed);
        cx.notify();
        true
    }

    pub fn set_folder_collapsed(
        &mut self,
        folder_id: &str,
        collapsed: bool,
        cx: &mut Context<Self>,
    ) -> bool {
        if !self.folders.set_collapsed(folder_id, collapsed) {
            return false;
        }
        self.persist_console(cx);
        cx.emit(AgentStoreEvent::Changed);
        cx.notify();
        true
    }

    pub fn toggle_folder_collapsed(&mut self, folder_id: &str, cx: &mut Context<Self>) -> bool {
        if !self.folders.toggle_collapsed(folder_id) {
            return false;
        }
        self.persist_console(cx);
        cx.emit(AgentStoreEvent::Changed);
        cx.notify();
        true
    }

    pub fn move_session_to_folder(
        &mut self,
        target: &SessionRef,
        folder_id: Option<&str>,
        cx: &mut Context<Self>,
    ) -> bool {
        let changed = match target {
            SessionRef::Live(session) => {
                let sid = session.read(cx).session_id().map(str::to_string);
                self.folders
                    .set_live_folder(session.entity_id(), sid.as_deref(), folder_id)
            }
            SessionRef::Saved(saved) => self.folders.set_session_folder(&saved.id, folder_id),
        };
        if changed {
            self.persist_console(cx);
            cx.emit(AgentStoreEvent::Changed);
            cx.notify();
        }
        changed
    }

    pub fn move_session_id_to_folder(
        &mut self,
        session_id: &str,
        folder_id: Option<&str>,
        cx: &mut Context<Self>,
    ) -> bool {
        if !self.folders.set_session_folder(session_id, folder_id) {
            return false;
        }
        self.persist_console(cx);
        cx.emit(AgentStoreEvent::Changed);
        cx.notify();
        true
    }

    pub fn new_session_in_folder(
        &mut self,
        folder_id: &str,
        agent_id: Option<&str>,
        mode: Option<ModeRole>,
        cx: &mut Context<Self>,
    ) -> Option<Entity<AgentSession>> {
        self.folders.folder(folder_id)?;
        let session = self.new_session_for(agent_id, mode, cx)?;
        let sid = session.read(cx).session_id().map(str::to_string);
        if self
            .folders
            .set_live_folder(session.entity_id(), sid.as_deref(), Some(folder_id))
        {
            self.persist_console(cx);
            cx.emit(AgentStoreEvent::Changed);
            cx.notify();
        }
        Some(session)
    }

    pub fn register_subagent_session(
        &mut self,
        child: &Entity<AgentSession>,
        parent_session_id: &str,
        cx: &mut Context<Self>,
    ) {
        let (sid, saved) = {
            let child = child.read(cx);
            (
                child.session_id().map(str::to_string),
                child.saved_subagent(),
            )
        };
        let mut changed = self.folders.register_subagent(
            Some(child.entity_id()),
            sid.as_deref(),
            parent_session_id,
        );
        if let (Some(sid), Some(saved)) = (sid.as_deref(), saved)
            && self.folders.subagents.get(sid) != Some(&saved)
        {
            self.folders.subagents.insert(sid.to_owned(), saved);
            changed = true;
        }
        if changed {
            self.persist_console(cx);
            cx.emit(AgentStoreEvent::Changed);
            cx.notify();
        }
    }

    pub fn forget_session(&mut self, session_id: &str, cx: &mut Context<Self>) -> bool {
        let removed_folder = self.folders.forget_session(session_id);
        let removed_mailbox = self.mailboxes.remove(session_id);
        if !removed_folder && !removed_mailbox {
            return false;
        }
        if removed_folder {
            self.persist_console(cx);
        }
        cx.emit(AgentStoreEvent::Changed);
        cx.notify();
        true
    }

    pub(in crate::model::store) fn sync_session_bindings(
        &mut self,
        session: &Entity<AgentSession>,
        cx: &App,
    ) -> bool {
        let entity_id = session.entity_id();
        let (session_id, parent_id) = {
            let session = session.read(cx);
            (
                session.session_id().map(str::to_string),
                session.parent_session_id().map(str::to_string),
            )
        };
        let Some(sid) = session_id.as_deref() else {
            return false;
        };
        let mut changed = self.folders.bind_session_id(entity_id, sid);
        if let Some(saved) = session.read(cx).saved_subagent()
            && self.folders.subagents.get(sid) != Some(&saved)
        {
            self.folders.subagents.insert(sid.to_owned(), saved);
            changed = true;
        }
        if let Some(parent) = parent_id.as_deref()
            && self.folders.parent_of_session(sid).is_none()
            && self
                .folders
                .register_subagent(Some(entity_id), Some(sid), parent)
        {
            changed = true;
        }
        changed
    }

    pub fn session_in_project(&self, session: &AgentSession, root: &std::path::Path) -> bool {
        session.model().info.cwd == root
            || (self.root() == Some(root)
                && session
                    .subagent_policy()
                    .is_some_and(|p| p.worktree_path.is_some())
                && session
                    .session_id()
                    .is_some_and(|id| self.parent_of_session(id).is_some()))
    }

    pub(in crate::model::store) fn restore_roots(
        &self,
        agent: &str,
        root: &std::path::Path,
        cx: &App,
    ) -> Vec<std::path::PathBuf> {
        let settings = flux_base::settings::file_path(cx);
        crate::model::history::SavedSubagent::restore_roots(
            agent,
            root,
            self.pending_open.as_ref(),
            &self.folders.subagents,
            settings.as_deref(),
        )
    }

    pub(in crate::model::store) fn restore_subagent_origin(
        &self,
        session: &mut AgentSession,
        saved_id: &str,
        cx: &App,
    ) {
        let Some(parent_session_id) = self.folders.parent_of_session(saved_id) else {
            return;
        };
        let parent_entity_id = self
            .live_session(parent_session_id, cx)
            .map(|parent| parent.entity_id());
        let saved = self.folders.subagents.get(saved_id);
        let mode_role = session.restore_subagent_constraints(saved, cx);
        let worktree_path = saved
            .filter(|saved| !saved.closed)
            .and_then(|saved| saved.isolated_root(flux_base::settings::file_path(cx).as_deref()))
            .filter(|path| path.is_dir());
        session.set_subagent_policy(SubagentPolicy {
            parent_session_id: parent_session_id.to_string(),
            parent_entity_id,
            worktree_path,
            mode_role,
        });
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;
    use crate::model::history::{parse_console, serialize_console};

    #[test]
    fn folder_crud_trims_rejects_empty_generates_unique_ids_and_returns_chats_to_root_on_delete() {
        let mut state = FolderState::default();
        assert!(state.create_folder("   ").is_none());

        let f1 = state.create_folder("  Backend  ").unwrap();
        let f2 = state.create_folder("Frontend").unwrap();
        assert_eq!(f1.name, "Backend");
        assert!(!f1.collapsed);
        assert_ne!(f1.id, f2.id);
        assert_eq!(state.folders().len(), 2);

        // Rename: trims, rejects empty or unchanged.
        assert!(!state.rename_folder(&f1.id, "  "));
        assert!(!state.rename_folder(&f1.id, "Backend"));
        assert!(!state.rename_folder("missing", "Other"));
        assert!(state.rename_folder(&f1.id, "  Core API  "));
        assert_eq!(state.folder(&f1.id).unwrap().name, "Core API");

        // Collapse and toggle.
        assert!(!state.set_collapsed(&f1.id, false));
        assert!(state.set_collapsed(&f1.id, true));
        assert!(state.folder(&f1.id).unwrap().collapsed);
        assert!(state.toggle_collapsed(&f1.id));
        assert!(!state.folder(&f1.id).unwrap().collapsed);
        assert!(!state.toggle_collapsed("missing"));

        // Bind both a live draft and a persisted session into f1, then delete f1.
        let draft = EntityId::from(10u64);
        assert!(state.set_live_folder(draft, None, Some(&f1.id)));
        assert!(state.set_session_folder("s-persisted", Some(&f1.id)));
        assert!(state.set_session_folder("s-other", Some(&f2.id)));

        assert!(state.delete_folder(&f1.id));
        assert!(!state.delete_folder(&f1.id));
        assert_eq!(state.folders().len(), 1);
        assert_eq!(state.folder_of_live(draft, None), None);
        assert_eq!(state.folder_of_session("s-persisted"), None);
        // Unrelated folder binding stays intact.
        assert_eq!(state.folder_of_session("s-other"), Some(f2.id.as_str()));
    }

    #[test]
    fn moving_drafts_identified_and_saved_sessions_rejects_unknown_folders() {
        let mut state = FolderState::default();
        let f1 = state.create_folder("A").unwrap();
        let f2 = state.create_folder("B").unwrap();
        let draft = EntityId::from(1u64);
        let live_id = EntityId::from(2u64);

        assert!(!state.set_live_folder(draft, None, Some("unknown")));
        assert!(!state.set_session_folder("s1", Some("unknown")));
        assert!(!state.set_session_folder("  ", Some(&f1.id)));

        // Move draft between folders and back to root.
        assert!(state.set_live_folder(draft, None, Some(&f1.id)));
        assert!(!state.set_live_folder(draft, None, Some(&f1.id)));
        assert_eq!(state.folder_of_live(draft, None), Some(f1.id.as_str()));
        assert!(state.set_live_folder(draft, None, Some(&f2.id)));
        assert_eq!(state.folder_of_live(draft, None), Some(f2.id.as_str()));
        assert!(state.set_live_folder(draft, None, None));
        assert_eq!(state.folder_of_live(draft, None), None);

        // Move identified live session and saved session.
        assert!(state.set_live_folder(live_id, Some("s-live"), Some(&f1.id)));
        assert_eq!(
            state.folder_of_live(live_id, Some("s-live")),
            Some(f1.id.as_str())
        );
        assert_eq!(state.folder_of_session("s-live"), Some(f1.id.as_str()));

        assert!(state.set_session_folder("s-saved", Some(&f2.id)));
        assert_eq!(state.folder_of_session("s-saved"), Some(f2.id.as_str()));
        assert!(state.set_session_folder("s-saved", None));
        assert_eq!(state.folder_of_session("s-saved"), None);
    }

    #[test]
    fn bind_session_id_promotes_draft_folder_and_parent_bindings() {
        let mut state = FolderState::default();
        let f1 = state.create_folder("Work").unwrap();
        assert!(state.set_session_folder("parent-1", Some(&f1.id)));

        let draft = EntityId::from(11u64);
        assert!(state.set_live_folder(draft, None, Some(&f1.id)));
        assert!(state.bind_session_id(draft, "real-1"));
        assert!(!state.bind_session_id(draft, "real-1"));
        assert_eq!(state.folder_of_session("real-1"), Some(f1.id.as_str()));
        assert_eq!(state.folder_of_live(draft, None), None);

        // Draft subagent receives its session_id and promotes parent + inherits folder.
        let sub_draft = EntityId::from(12u64);
        assert!(state.register_subagent(Some(sub_draft), None, "parent-1"));
        assert_eq!(state.parent_of_live(sub_draft, None), Some("parent-1"));
        assert_eq!(state.folder_of_live(sub_draft, None), Some(f1.id.as_str()));

        assert!(state.bind_session_id(sub_draft, "sub-1"));
        assert_eq!(state.parent_of_session("sub-1"), Some("parent-1"));
        assert_eq!(state.folder_of_session("sub-1"), Some(f1.id.as_str()));
        assert_eq!(state.children_of("parent-1"), vec!["sub-1".to_string()]);
    }

    #[test]
    fn bindings_survive_close_unload_serialization_and_reload() {
        let mut state = FolderState::default();
        let f1 = state.create_folder("Release").unwrap();
        let live_parent = EntityId::from(21u64);
        let live_child = EntityId::from(22u64);
        let unsent_draft = EntityId::from(23u64);

        assert!(state.set_live_folder(live_parent, Some("p1"), Some(&f1.id)));
        assert!(state.register_subagent(Some(live_child), Some("c1"), "p1"));
        assert!(state.set_live_folder(unsent_draft, None, Some(&f1.id)));

        // Closing/unloading live entities clears only unsent drafts, never persisted bindings.
        state.forget_live_entity(live_parent);
        state.forget_live_entity(live_child);
        state.forget_live_entity(unsent_draft);
        assert_eq!(state.folder_of_live(unsent_draft, None), None);
        assert_eq!(state.folder_of_session("p1"), Some(f1.id.as_str()));
        assert_eq!(state.folder_of_session("c1"), Some(f1.id.as_str()));
        assert_eq!(state.parent_of_session("c1"), Some("p1"));

        // Persist into ConsoleState -> JSON -> parse -> load_from (with now & archived empty).
        let mut console = ConsoleState::default();
        state.write_to(&mut console);
        let serialized = serialize_console(&BTreeMap::from([("/repo".to_string(), console)]));
        let parsed = parse_console(&serialized);
        let mut reloaded = FolderState::default();
        reloaded.load_from(&parsed["/repo"]);

        assert_eq!(reloaded.folders(), std::slice::from_ref(&f1));
        assert_eq!(reloaded.folder_of_session("p1"), Some(f1.id.as_str()));
        assert_eq!(reloaded.folder_of_session("c1"), Some(f1.id.as_str()));
        assert_eq!(reloaded.parent_of_session("c1"), Some("p1"));
        assert_eq!(reloaded.children_of("p1"), vec!["c1".to_string()]);

        // Hard delete removes session's persistent bindings.
        assert!(reloaded.forget_session("c1"));
        assert!(!reloaded.forget_session("c1"));
        assert_eq!(reloaded.parent_of_session("c1"), None);
        assert_eq!(reloaded.folder_of_session("c1"), None);
    }

    #[test]
    fn subagents_inherit_parent_folder_cascade_moves_and_reject_self_parenting() {
        let mut state = FolderState::default();
        let f1 = state.create_folder("Alpha").unwrap();
        let f2 = state.create_folder("Beta").unwrap();

        assert!(!state.register_subagent(None, Some("p1"), "p1"));
        assert!(!state.register_subagent(None, Some("c1"), "   "));
        assert!(!state.register_subagent(None, None, "p1"));

        assert!(state.set_session_folder("p1", Some(&f1.id)));
        let draft_child = EntityId::from(31u64);
        assert!(state.register_subagent(None, Some("c1"), "p1"));
        assert!(state.register_subagent(Some(draft_child), None, "p1"));
        assert_eq!(state.folder_of_session("c1"), Some(f1.id.as_str()));
        assert_eq!(
            state.folder_of_live(draft_child, None),
            Some(f1.id.as_str())
        );

        // Moving parent cascades to both persisted and draft children.
        assert!(state.set_session_folder("p1", Some(&f2.id)));
        assert_eq!(state.folder_of_session("p1"), Some(f2.id.as_str()));
        assert_eq!(state.folder_of_session("c1"), Some(f2.id.as_str()));
        assert_eq!(
            state.folder_of_live(draft_child, None),
            Some(f2.id.as_str())
        );

        // Deleting parent's folder returns parent and children to root while keeping parent link.
        assert!(state.delete_folder(&f2.id));
        assert_eq!(state.folder_of_session("p1"), None);
        assert_eq!(state.folder_of_session("c1"), None);
        assert_eq!(state.folder_of_live(draft_child, None), None);
        assert_eq!(state.parent_of_session("c1"), Some("p1"));
        assert_eq!(state.parent_of_live(draft_child, None), Some("p1"));

        // Moving parent to f1 then back to root cascades both directions.
        assert!(state.set_session_folder("p1", Some(&f1.id)));
        assert_eq!(state.folder_of_session("c1"), Some(f1.id.as_str()));
        assert!(state.set_session_folder("p1", None));
        assert_eq!(state.folder_of_session("c1"), None);
        assert_eq!(state.folder_of_live(draft_child, None), None);
    }
}
