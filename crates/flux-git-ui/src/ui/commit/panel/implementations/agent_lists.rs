//! What the agents changed: their changelists in the panel.

use crate::Change;
use crate::model::commit::panel::{
    AgentGroups, AgentList, AgentTarget, GroupKind, RowKey, claude_lists_from,
    committed_files_for_stopped,
};
use crate::ui::commit::panel::{CommitPanel, MoveToChanges};
use flux_base::agent_registry;
use gpui::{App, Context, EntityId, Window};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

impl CommitPanel {
    /// The files each session of the window changed (none while Claude Code is off).
    pub(in crate::ui::commit::panel) fn read_claude_lists(&self, cx: &App) -> Vec<AgentList> {
        if !agent_registry::has_enabled_agent(cx) {
            return Vec::new();
        }
        claude_lists_from(
            self.claude.changelists(cx),
            flux_editor::navigation::canonical,
        )
    }

    /// Chats restored but not read yet (lazy chats, release 0.9.0) don't know their changed files:
    /// while the panel is on screen they are read one at a time, and each goes from memory again
    /// unless a chat shows it.
    pub(in crate::ui::commit::panel) fn read_unread_chats(&mut self, cx: &mut Context<Self>) {
        if self.chat_read.is_some() || !agent_registry::has_enabled_agent(cx) {
            return;
        }
        let Some(read) = self.claude.read_next_unread_chat(cx) else {
            return;
        };
        self.chat_read = Some(cx.spawn(async move |this, cx| {
            read.await;
            this.update(cx, |this, cx| {
                this.chat_read = None;
                // The next one, if the panel is still on screen.
                cx.notify();
            })
            .ok();
        }));
    }

    /// A session came or went, changed files or its title: the tree follows when the changelists
    /// differ.
    pub(in crate::ui::commit::panel) fn claude_changed(&mut self, cx: &mut Context<Self>) {
        let lists = self.read_claude_lists(cx);
        let alive = self.claude.alive_sessions(cx);
        self.claude_checked
            .retain(|session| alive.contains(session));
        if lists != self.claude_lists {
            self.claude_lists = lists;
            self.claude_groups = AgentGroups::build(&self.claude_lists);
            self.changes_changed(cx);
        } else {
            // The generate button follows `claude`'s state.
            cx.notify();
        }
    }

    /// A session that came without a process (resumed after a restart) may list files committed
    /// since Claude changed them: once git's status is in, those leave its changelist. A session
    /// seen running isn't checked — its newest edit may not be in the status yet.
    pub(in crate::ui::commit::panel) fn check_stopped_sessions(&mut self, cx: &mut Context<Self>) {
        if !self.status_loaded(cx) || self.claude_lists.is_empty() {
            return;
        }
        let changed: HashSet<&Path> = self
            .changes
            .iter()
            .map(|change| change.path.as_path())
            .collect();
        let forget = committed_files_for_stopped(
            &self.claude_lists,
            &changed,
            &mut self.claude_checked,
            |session| self.claude.session_state(session, cx),
        );
        for (session, paths) in forget {
            self.forget_claude_files(session, &paths, cx);
        }
    }

    /// The files leave a session's changelist (committed, rolled back, moved to "Changes").
    pub(in crate::ui::commit::panel) fn forget_claude_files(
        &mut self,
        session: EntityId,
        paths: &[PathBuf],
        cx: &mut Context<Self>,
    ) {
        self.claude.forget_changed_files(session, paths, cx);
    }

    /// The changelist file behind a change: its session and the path as Claude wrote it.
    pub(in crate::ui::commit::panel) fn claude_file(
        &self,
        change: &Change,
    ) -> Option<(EntityId, PathBuf)> {
        let session = self.claude_groups.owner(change)?;
        let list = self
            .claude_lists
            .iter()
            .find(|list| list.session == session)?;
        let file = list
            .files
            .iter()
            .find(|file| file.key == change.path || file.path == change.path)?;
        Some((session, file.path.clone()))
    }

    /// A change's text before Claude: `Some(None)` — Claude created the file; `None` — not a file
    /// of a changelist.
    pub(in crate::ui::commit::panel) fn claude_original(
        &self,
        change: &Change,
        cx: &App,
    ) -> Option<Option<Arc<str>>> {
        let (session, path) = self.claude_file(change)?;
        self.claude.original_text(session, &path, cx)
    }

    /// Whether the selected row is in a Claude changelist (the session).
    pub(in crate::ui::commit::panel) fn selected_claude_session(&self) -> Option<EntityId> {
        match &self.selected_row()?.key {
            RowKey::Group(_, GroupKind::Claude(session))
            | RowKey::Dir(_, GroupKind::Claude(session), _) => Some(*session),
            RowKey::File(_) => {
                let change = self.selected_file()?;
                self.claude_groups.owner(change)
            }
            _ => None,
        }
    }

    /// The selected files of a Claude changelist: each with its session, Claude's path and its
    /// text before Claude.
    pub(in crate::ui::commit::panel) fn selected_claude_files(&self, cx: &App) -> Vec<AgentTarget> {
        let Some(row) = self.selected_row() else {
            return Vec::new();
        };
        row.files
            .iter()
            .filter_map(|&index| self.changes.get(index))
            .filter_map(|change| {
                let (session, path) = self.claude_file(change)?;
                let original = self.claude_original(change, cx)?;
                Some(AgentTarget {
                    change: change.clone(),
                    session,
                    path,
                    original,
                })
            })
            .collect()
    }

    /// "Move to Changes": the selected files leave their Claude changelist.
    pub(in crate::ui::commit::panel) fn move_to_changes(
        &mut self,
        _: &MoveToChanges,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let targets = self.selected_claude_files(cx);
        let mut by_session: Vec<(EntityId, Vec<PathBuf>)> = Vec::new();
        for target in targets {
            match by_session.iter_mut().find(|(id, _)| *id == target.session) {
                Some((_, paths)) => paths.push(target.path),
                None => by_session.push((target.session, vec![target.path])),
            }
        }
        for (session, paths) in by_session {
            self.forget_claude_files(session, &paths, cx);
        }
    }
}
