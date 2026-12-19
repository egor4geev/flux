use std::collections::HashMap;
use std::path::PathBuf;
use std::time::SystemTime;

use flux_git::FileStatus;
use gpui::EntityId;

use crate::git::Change;
use crate::git::model::commit::panel::{ClaudeGroups, ClaudeList, GroupKind};

// --- Claude's changelists (part 9.2) ---

impl ClaudeGroups {
    pub fn build(lists: &[ClaudeList]) -> Self {
        let mut owners: HashMap<PathBuf, (EntityId, SystemTime)> = HashMap::new();
        for list in lists {
            for file in &list.files {
                for path in [&file.key, &file.path] {
                    let later = owners
                        .get(path)
                        .is_none_or(|(_, changed_at)| file.changed_at >= *changed_at);
                    if later {
                        owners.insert(path.clone(), (list.session, file.changed_at));
                    }
                }
            }
        }
        ClaudeGroups {
            sessions: lists
                .iter()
                .map(|list| {
                    (
                        list.session,
                        list.agent_id.clone(),
                        list.agent_name.clone(),
                        list.title.clone(),
                    )
                })
                .collect(),
            owners,
        }
    }

    /// The session whose changelist has the change; a conflicted file stays with the conflicts.
    pub fn owner(&self, change: &Change) -> Option<EntityId> {
        if change.status == FileStatus::Conflicted {
            return None;
        }
        self.owners.get(&change.path).map(|(session, _)| *session)
    }

    pub fn title(&self, session: EntityId) -> Option<&str> {
        self.sessions
            .iter()
            .find(|(id, _, _, _)| *id == session)
            .map(|(_, _, _, title)| title.as_str())
    }

    pub fn agent(&self, session: EntityId) -> Option<(&str, &str)> {
        self.sessions
            .iter()
            .find(|(id, _, _, _)| *id == session)
            .map(|(_, agent_id, agent_name, _)| (agent_id.as_str(), agent_name.as_str()))
    }

    /// The group of a change.
    pub(in crate::git::model::commit::panel) fn group_of(&self, change: &Change) -> GroupKind {
        match self.owner(change) {
            Some(session) => GroupKind::Claude(session),
            None => GroupKind::of(change.status),
        }
    }

    /// Every group, in order: the conflicts, the sessions' changelists, the rest.
    pub(in crate::git::model::commit::panel) fn order(&self) -> Vec<GroupKind> {
        let mut groups = vec![GroupKind::Conflicts];
        groups.extend(
            self.sessions
                .iter()
                .map(|(session, _, _, _)| GroupKind::Claude(*session)),
        );
        groups.extend([GroupKind::Changes, GroupKind::Unversioned]);
        groups
    }
}
