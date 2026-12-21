use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use flux_git::FileStatus;
use gpui::EntityId;

use crate::git::Change;
use crate::git::api::{AgentChangelist, AgentSessionState};
use crate::git::model::commit::panel::{ClaudeFile, ClaudeGroups, ClaudeList, GroupKind};

/// Builds commit-panel changelists from the agent source's snapshots, computing each file's
/// canonical key and dropping sessions with no files.
pub(in crate::git) fn claude_lists_from(
    lists: Vec<AgentChangelist>,
    canonicalize: impl Fn(&Path) -> PathBuf,
) -> Vec<ClaudeList> {
    lists
        .into_iter()
        .filter(|list| !list.files.is_empty())
        .map(|list| ClaudeList {
            session: list.session,
            agent_id: list.agent_id,
            agent_name: list.agent_name,
            title: list.title,
            files: list
                .files
                .into_iter()
                .map(|file| ClaudeFile {
                    key: canonicalize(&file.path),
                    path: file.path,
                    changed_at: file.changed_at,
                })
                .collect(),
        })
        .collect()
}

/// Finds files from stopped (restored, process-less) sessions that are no longer in git's working
/// changes, recording inspected non-loading sessions in `checked`.
pub(in crate::git) fn committed_files_for_stopped(
    lists: &[ClaudeList],
    changed: &HashSet<&Path>,
    checked: &mut HashSet<EntityId>,
    state_of: impl Fn(EntityId) -> Option<AgentSessionState>,
) -> Vec<(EntityId, Vec<PathBuf>)> {
    let mut forget = Vec::new();
    for list in lists {
        if checked.contains(&list.session) {
            continue;
        }
        let Some(state) = state_of(list.session) else {
            continue;
        };
        if state == AgentSessionState::Loading {
            continue;
        }
        checked.insert(list.session);
        if state == AgentSessionState::Started {
            continue;
        }
        let committed: Vec<PathBuf> = list
            .files
            .iter()
            .filter(|file| {
                !changed.contains(file.key.as_path()) && !changed.contains(file.path.as_path())
            })
            .map(|file| file.path.clone())
            .collect();
        if !committed.is_empty() {
            forget.push((list.session, committed));
        }
    }
    forget
}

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

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use crate::git::api::AgentChangedFile;

    use super::*;

    fn session_id(index: u64) -> EntityId {
        EntityId::from(index)
    }

    #[test]
    fn changelist_conversion_drops_empty_and_canonicalizes_keys() {
        let t = SystemTime::UNIX_EPOCH + Duration::from_secs(10);
        let lists = claude_lists_from(
            vec![
                AgentChangelist {
                    session: session_id(1),
                    agent_id: "claude".into(),
                    agent_name: "Claude".into(),
                    title: "Empty".into(),
                    files: Vec::new(),
                },
                AgentChangelist {
                    session: session_id(2),
                    agent_id: "gemini".into(),
                    agent_name: "Gemini".into(),
                    title: "Refactor".into(),
                    files: vec![AgentChangedFile {
                        path: PathBuf::from("/link/repo/src/lib.rs"),
                        changed_at: t,
                    }],
                },
            ],
            |path| PathBuf::from(path.to_string_lossy().replace("/link/", "/real/")),
        );
        assert_eq!(lists.len(), 1);
        assert_eq!(lists[0].session, session_id(2));
        assert_eq!(lists[0].agent_id, "gemini");
        assert_eq!(
            lists[0].files[0].path,
            PathBuf::from("/link/repo/src/lib.rs")
        );
        assert_eq!(
            lists[0].files[0].key,
            PathBuf::from("/real/repo/src/lib.rs")
        );
    }

    #[test]
    fn stopped_session_pruning_respects_lifecycle_and_canonical_paths() {
        let t = SystemTime::UNIX_EPOCH + Duration::from_secs(20);
        let loading = session_id(1);
        let started = session_id(2);
        let stopped = session_id(3);
        let lists = claude_lists_from(
            vec![
                AgentChangelist {
                    session: loading,
                    agent_id: "claude".into(),
                    agent_name: "Claude".into(),
                    title: "Loading".into(),
                    files: vec![AgentChangedFile {
                        path: PathBuf::from("/repo/loading.rs"),
                        changed_at: t,
                    }],
                },
                AgentChangelist {
                    session: started,
                    agent_id: "claude".into(),
                    agent_name: "Claude".into(),
                    title: "Started".into(),
                    files: vec![AgentChangedFile {
                        path: PathBuf::from("/repo/started.rs"),
                        changed_at: t,
                    }],
                },
                AgentChangelist {
                    session: stopped,
                    agent_id: "claude".into(),
                    agent_name: "Claude".into(),
                    title: "Stopped".into(),
                    files: vec![
                        AgentChangedFile {
                            path: PathBuf::from("/link/repo/still_dirty.rs"),
                            changed_at: t,
                        },
                        AgentChangedFile {
                            path: PathBuf::from("/link/repo/already_committed.rs"),
                            changed_at: t,
                        },
                    ],
                },
            ],
            |path| PathBuf::from(path.to_string_lossy().replace("/link/", "/real/")),
        );
        let dirty = PathBuf::from("/real/repo/still_dirty.rs");
        let changed: HashSet<&Path> = HashSet::from([dirty.as_path()]);
        let mut checked = HashSet::new();

        let forget = committed_files_for_stopped(&lists, &changed, &mut checked, |id| {
            if id == loading {
                Some(AgentSessionState::Loading)
            } else if id == started {
                Some(AgentSessionState::Started)
            } else if id == stopped {
                Some(AgentSessionState::Stopped)
            } else {
                None
            }
        });

        assert!(!checked.contains(&loading));
        assert!(checked.contains(&started));
        assert!(checked.contains(&stopped));
        assert_eq!(
            forget,
            vec![(
                stopped,
                vec![PathBuf::from("/link/repo/already_committed.rs")]
            )]
        );
    }
}
