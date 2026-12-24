use crate::model::console::{ConsoleRowKind, NavOutcome, ROOT_HISTORY, RowId, RowKey, Section};

/// Moves selection vertically (`-1` for ↑, `+1` for ↓) across all visible console rows.
pub(crate) fn step_vertical(
    keys: &[RowKey],
    current: Option<&RowKey>,
    delta: isize,
) -> Option<RowKey> {
    if keys.is_empty() {
        return None;
    }
    let index = current.and_then(|sel| keys.iter().position(|key| key == sel));
    let next = match index {
        None if delta > 0 => 0,
        None => keys.len() - 1,
        Some(idx) => (idx as isize + delta).clamp(0, keys.len() as isize - 1) as usize,
    };
    Some(keys[next].clone())
}

/// Computes the `→` (`ExpandOrChild`) navigation outcome on the currently selected row.
pub(crate) fn step_right<'a>(
    rows: impl IntoIterator<Item = (&'a RowKey, &'a ConsoleRowKind)>,
    selected: &RowKey,
) -> NavOutcome {
    let items: Vec<(&RowKey, &ConsoleRowKind)> = rows.into_iter().collect();
    let Some(index) = items.iter().position(|(key, _)| *key == selected) else {
        return NavOutcome::None;
    };
    match items[index].1 {
        ConsoleRowKind::Folder {
            folder_id,
            collapsed: true,
            ..
        } => NavOutcome::SetFolderCollapsed {
            folder_id: folder_id.clone(),
            collapsed: false,
        },
        ConsoleRowKind::Folder {
            folder_id,
            collapsed: false,
            ..
        } => {
            if let Some((next_key, next_kind)) = items.get(index + 1) {
                let is_child = match next_kind {
                    ConsoleRowKind::FolderHistory { folder_id: f, .. } => f == folder_id,
                    ConsoleRowKind::Session {
                        folder_id: Some(f),
                        in_folder: true,
                        ..
                    } => f == folder_id,
                    _ => false,
                };
                if is_child {
                    return NavOutcome::Select((*next_key).clone());
                }
            }
            NavOutcome::None
        }
        ConsoleRowKind::FolderHistory {
            folder_id,
            open: false,
            ..
        } => NavOutcome::SetFolderHistoryOpen {
            folder_id: folder_id.clone(),
            open: true,
        },
        ConsoleRowKind::FolderHistory {
            folder_id,
            open: true,
            ..
        } => {
            if let Some((next_key, next_kind)) = items.get(index + 1)
                && next_key.section == Section::FolderHistory
                && matches!(
                    next_kind,
                    ConsoleRowKind::Session { folder_id: f, .. }
                        if f.as_deref().unwrap_or(ROOT_HISTORY) == folder_id
                )
            {
                return NavOutcome::Select((*next_key).clone());
            }
            NavOutcome::None
        }
        ConsoleRowKind::Session {
            subagent_count,
            subagents_collapsed: true,
            parent_key: Some(pk),
            ..
        } if *subagent_count > 0 => NavOutcome::SetSubagentsCollapsed {
            parent_key: pk.clone(),
            collapsed: false,
        },
        ConsoleRowKind::Session {
            subagent_count,
            subagents_collapsed: false,
            parent_key: Some(pk),
            ..
        } if *subagent_count > 0 => {
            if let Some((next_key, ConsoleRowKind::Subagent { parent_key, .. })) =
                items.get(index + 1)
                && parent_key == pk
            {
                return NavOutcome::Select((*next_key).clone());
            }
            NavOutcome::None
        }
        _ => NavOutcome::None,
    }
}

/// Computes the `←` (`CollapseOrParent`) navigation outcome on the currently selected row.
pub(crate) fn step_left<'a>(
    rows: impl IntoIterator<Item = (&'a RowKey, &'a ConsoleRowKind)>,
    selected: &RowKey,
) -> NavOutcome {
    let items: Vec<(&RowKey, &ConsoleRowKind)> = rows.into_iter().collect();
    let Some(index) = items.iter().position(|(key, _)| *key == selected) else {
        return NavOutcome::None;
    };
    let (current_key, current_kind) = items[index];
    match current_kind {
        ConsoleRowKind::Folder {
            folder_id,
            collapsed: false,
            ..
        } => NavOutcome::SetFolderCollapsed {
            folder_id: folder_id.clone(),
            collapsed: true,
        },
        ConsoleRowKind::FolderHistory {
            folder_id,
            open: true,
            ..
        } => NavOutcome::SetFolderHistoryOpen {
            folder_id: folder_id.clone(),
            open: false,
        },
        ConsoleRowKind::FolderHistory {
            folder_id,
            open: false,
            ..
        } => select_folder_if_visible(&items, folder_id),
        ConsoleRowKind::Session {
            subagent_count,
            subagents_collapsed: false,
            parent_key: Some(pk),
            ..
        } if *subagent_count > 0 => NavOutcome::SetSubagentsCollapsed {
            parent_key: pk.clone(),
            collapsed: true,
        },
        ConsoleRowKind::Session {
            in_folder: true,
            folder_id: Some(fid),
            ..
        } => select_folder_if_visible(&items, fid),
        ConsoleRowKind::Session { .. } if current_key.section == Section::FolderHistory => {
            select_if_visible(
                &items,
                RowKey {
                    section: Section::Now,
                    id: RowId::FolderHistory(ROOT_HISTORY.to_string()),
                },
            )
        }
        ConsoleRowKind::Subagent { parent_key, .. } => items[..index]
            .iter()
            .rev()
            .find(|(key, kind)| {
                key.section == current_key.section
                    && matches!(
                        kind,
                        ConsoleRowKind::Session {
                            parent_key: Some(pk),
                            ..
                        } if pk == parent_key
                    )
            })
            .map(|(key, _)| NavOutcome::Select((*key).clone()))
            .unwrap_or(NavOutcome::None),
        _ => NavOutcome::None,
    }
}

fn select_folder_if_visible(items: &[(&RowKey, &ConsoleRowKind)], folder_id: &str) -> NavOutcome {
    select_if_visible(
        items,
        RowKey {
            section: Section::Folders,
            id: RowId::Folder(folder_id.to_string()),
        },
    )
}

fn select_if_visible(items: &[(&RowKey, &ConsoleRowKind)], wanted: RowKey) -> NavOutcome {
    if items.iter().any(|(key, _)| *key == &wanted) {
        NavOutcome::Select(wanted)
    } else {
        NavOutcome::None
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, SystemTime};

    use gpui::EntityId;

    use super::*;
    use crate::model::console::{SessionNode, TreeOptions, project_tree};
    use crate::model::history::ChatFolder;

    fn sample_nodes(now: SystemTime) -> (Vec<ChatFolder>, Vec<SessionNode>) {
        let folders = vec![ChatFolder {
            id: "f1".into(),
            name: "Work".into(),
            collapsed: false,
        }];
        let p1 = SessionNode {
            row_id: RowId::Live(EntityId::from(1)),
            session_id: Some("p1".into()),
            agent_id: "claude".into(),
            title: "Parent".into(),
            prompt: None,
            modified: now,
            in_now: true,
            archived: false,
            folder_id: Some("f1".into()),
            parent_session_id: None,
            is_working: false,
            waiting_permission: false,
            waiting_question: false,
            unseen: false,
        };
        let c1 = SessionNode {
            row_id: RowId::Live(EntityId::from(2)),
            session_id: Some("c1".into()),
            agent_id: "gemini".into(),
            title: "Sub".into(),
            prompt: None,
            modified: now,
            in_now: true,
            archived: false,
            folder_id: Some("f1".into()),
            parent_session_id: Some("p1".into()),
            is_working: false,
            waiting_permission: false,
            waiting_question: false,
            unseen: false,
        };
        let h1 = SessionNode {
            row_id: RowId::Saved("h1".into()),
            session_id: Some("h1".into()),
            agent_id: "claude".into(),
            title: "Old".into(),
            prompt: None,
            modified: now - Duration::from_secs(3600),
            in_now: false,
            archived: false,
            folder_id: Some("f1".into()),
            parent_session_id: None,
            is_working: false,
            waiting_permission: false,
            waiting_question: false,
            unseen: false,
        };
        (folders, vec![p1, c1, h1])
    }

    #[test]
    fn keyboard_navigation_steps_vertically_and_expands_or_enters_children() {
        let now = SystemTime::now();
        let (mut folders, nodes) = sample_nodes(now);
        let mut opts = TreeOptions::default();
        opts.folder_history_open.insert("f1".into());
        let tree = project_tree(&folders, &nodes, &opts, now);

        let pairs: Vec<(&RowKey, &ConsoleRowKind)> =
            tree.rows.iter().map(|r| (&r.key, &r.kind)).collect();
        let keys: Vec<RowKey> = tree.rows.iter().map(|r| r.key.clone()).collect();
        let f_key = RowKey {
            section: Section::Folders,
            id: RowId::Folder("f1".into()),
        };
        let p_key = RowKey {
            section: Section::Folders,
            id: RowId::Live(EntityId::from(1)),
        };
        let sub_key = RowKey {
            section: Section::Folders,
            id: RowId::Live(EntityId::from(2)),
        };
        let fh_key = RowKey {
            section: Section::Folders,
            id: RowId::FolderHistory("f1".into()),
        };
        let h_key = RowKey {
            section: Section::FolderHistory,
            id: RowId::Saved("h1".into()),
        };

        // Vertical stepping across all 5 visible rows.
        assert_eq!(step_vertical(&keys, None, 1), Some(f_key.clone()));
        assert_eq!(step_vertical(&keys, Some(&f_key), 1), Some(p_key.clone()));
        assert_eq!(step_vertical(&keys, Some(&p_key), 1), Some(sub_key.clone()));
        assert_eq!(
            step_vertical(&keys, Some(&sub_key), 1),
            Some(fh_key.clone())
        );
        assert_eq!(step_vertical(&keys, Some(&fh_key), 1), Some(h_key.clone()));
        assert_eq!(step_vertical(&keys, Some(&h_key), -1), Some(fh_key.clone()));

        // Right on expanded nodes enters their first child.
        assert_eq!(
            step_right(pairs.iter().copied(), &f_key),
            NavOutcome::Select(p_key.clone())
        );
        assert_eq!(
            step_right(pairs.iter().copied(), &p_key),
            NavOutcome::Select(sub_key)
        );
        assert_eq!(
            step_right(pairs.iter().copied(), &fh_key),
            NavOutcome::Select(h_key)
        );

        // Collapsed folder / subagents / history: Right expands them.
        opts.collapsed_parents.insert("p1".into());
        opts.folder_history_open.clear();
        let tree_c = project_tree(&folders, &nodes, &opts, now);
        let pairs_c: Vec<(&RowKey, &ConsoleRowKind)> =
            tree_c.rows.iter().map(|r| (&r.key, &r.kind)).collect();
        assert_eq!(
            step_right(pairs_c.iter().copied(), &p_key),
            NavOutcome::SetSubagentsCollapsed {
                parent_key: "p1".into(),
                collapsed: false,
            }
        );
        assert_eq!(
            step_right(pairs_c.iter().copied(), &fh_key),
            NavOutcome::SetFolderHistoryOpen {
                folder_id: "f1".into(),
                open: true,
            }
        );

        folders[0].collapsed = true;
        let tree_f = project_tree(&folders, &nodes, &opts, now);
        let pairs_f: Vec<(&RowKey, &ConsoleRowKind)> =
            tree_f.rows.iter().map(|r| (&r.key, &r.kind)).collect();
        assert_eq!(
            step_right(pairs_f.iter().copied(), &f_key),
            NavOutcome::SetFolderCollapsed {
                folder_id: "f1".into(),
                collapsed: false,
            }
        );
    }

    #[test]
    fn keyboard_navigation_collapses_or_returns_to_parent() {
        let now = SystemTime::now();
        let (folders, nodes) = sample_nodes(now);
        let mut opts = TreeOptions::default();
        opts.folder_history_open.insert("f1".into());
        let tree = project_tree(&folders, &nodes, &opts, now);
        let pairs: Vec<(&RowKey, &ConsoleRowKind)> =
            tree.rows.iter().map(|r| (&r.key, &r.kind)).collect();

        let f_key = RowKey {
            section: Section::Folders,
            id: RowId::Folder("f1".into()),
        };
        let p_key = RowKey {
            section: Section::Folders,
            id: RowId::Live(EntityId::from(1)),
        };
        let sub_key = RowKey {
            section: Section::Folders,
            id: RowId::Live(EntityId::from(2)),
        };
        let fh_key = RowKey {
            section: Section::Folders,
            id: RowId::FolderHistory("f1".into()),
        };

        // Left collapses open nodes or moves from subagent to parent.
        assert_eq!(
            step_left(pairs.iter().copied(), &sub_key),
            NavOutcome::Select(p_key.clone())
        );
        assert_eq!(
            step_left(pairs.iter().copied(), &p_key),
            NavOutcome::SetSubagentsCollapsed {
                parent_key: "p1".into(),
                collapsed: true,
            }
        );
        assert_eq!(
            step_left(pairs.iter().copied(), &fh_key),
            NavOutcome::SetFolderHistoryOpen {
                folder_id: "f1".into(),
                open: false,
            }
        );
        assert_eq!(
            step_left(pairs.iter().copied(), &f_key),
            NavOutcome::SetFolderCollapsed {
                folder_id: "f1".into(),
                collapsed: true,
            }
        );

        // Once subagents & history are closed, Left moves up to the enclosing folder.
        opts.collapsed_parents.insert("p1".into());
        opts.folder_history_open.clear();
        let tree_c = project_tree(&folders, &nodes, &opts, now);
        let pairs_c: Vec<(&RowKey, &ConsoleRowKind)> =
            tree_c.rows.iter().map(|r| (&r.key, &r.kind)).collect();
        assert_eq!(
            step_left(pairs_c.iter().copied(), &p_key),
            NavOutcome::Select(f_key.clone())
        );
        assert_eq!(
            step_left(pairs_c.iter().copied(), &fh_key),
            NavOutcome::Select(f_key)
        );
    }
}
