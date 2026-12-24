use std::collections::{HashMap, HashSet};
use std::time::{Duration, SystemTime};

use crate::model::console::{
    AggregateStatus, ConsoleRowKind, Projection, PureRow, PureTree, RowId, RowKey, Section,
    SessionNode, TreeOptions,
};
use crate::model::history::ChatFolder;

/// The history of the sessions in no folder, among the folders' ids.
pub(crate) const ROOT_HISTORY: &str = "";

/// How long a session counts as recent (12 hours).
pub(in crate::model::console) const RECENT: Duration = Duration::from_secs(12 * 60 * 60);

/// How long the history under "Now" reaches back (7 days); the rest is in "Sessions".
pub(in crate::model::console) const WEEK: Duration = Duration::from_secs(7 * 24 * 60 * 60);

/// A level-1 session index paired with its attached level-2 subagent indices.
type Branch = (usize, Vec<usize>);

/// Projects folders and sessions into the flat list of console rows without GPUI: each folder
/// with its active sessions and its history, then "Now" — the sessions in no folder — with the
/// history of the last week.
pub(in crate::model::console) fn project_tree(
    folders: &[ChatFolder],
    nodes: &[SessionNode],
    opts: &TreeOptions,
    now: SystemTime,
) -> PureTree {
    let view = Projection {
        folders,
        nodes,
        opts,
        now,
        valid_folders: folders.iter().map(|f| f.id.as_str()).collect(),
        folder_names: folders
            .iter()
            .map(|f| (f.id.as_str(), f.name.as_str()))
            .collect(),
        title_by_sid: nodes
            .iter()
            .filter_map(|node| Some((node.session_id.as_deref()?, node.title.as_str())))
            .collect(),
        searching: !opts.query.trim().is_empty(),
    };
    let branches: Vec<Branch> = build_branches(nodes, &view.valid_folders, now)
        .into_iter()
        .filter_map(|branch| filter_branch(branch, nodes, opts.agent_filter.as_deref()))
        .filter_map(|branch| view.search_branch(branch))
        .collect();

    let mut rows = Vec::new();
    view.emit_folders(&branches, &mut rows);
    let (now_count, now_aggregate) = view.emit_now(&branches, &mut rows);
    PureTree {
        rows,
        has_any_folders: !folders.is_empty(),
        now_count,
        now_aggregate,
    }
}

fn effective_folder<'a>(node: &'a SessionNode, valid_folders: &HashSet<&str>) -> Option<&'a str> {
    node.folder_id
        .as_deref()
        .filter(|fid| valid_folders.contains(fid))
}

fn parent_key_for(node: &SessionNode) -> String {
    if let Some(sid) = &node.session_id {
        return sid.clone();
    }
    match &node.row_id {
        RowId::Live(id) => format!("live:{}", id.as_u64()),
        RowId::Saved(id) => id.clone(),
        RowId::Folder(id) => format!("folder:{id}"),
        RowId::FolderHistory(id) => format!("folder-history:{id}"),
    }
}

fn age(node: &SessionNode, now: SystemTime) -> Duration {
    now.duration_since(node.modified).unwrap_or_default()
}

fn parent_visible_in_history(
    parent: &SessionNode,
    valid_folders: &HashSet<&str>,
    now: SystemTime,
) -> bool {
    effective_folder(parent, valid_folders).is_some() || age(parent, now) < WEEK
}

/// Groups non-archived nodes into level-1 parents and their attached level-2 subagents.
fn build_branches(
    nodes: &[SessionNode],
    valid_folders: &HashSet<&str>,
    now: SystemTime,
) -> Vec<Branch> {
    let mut node_by_sid: HashMap<&str, usize> = HashMap::new();
    for (idx, node) in nodes.iter().enumerate() {
        let Some(sid) = node.session_id.as_deref() else {
            continue;
        };
        node_by_sid
            .entry(sid)
            .and_modify(|existing| {
                if node.in_now && !nodes[*existing].in_now {
                    *existing = idx;
                }
            })
            .or_insert(idx);
    }

    let mut children_by_parent: HashMap<usize, Vec<usize>> = HashMap::new();
    let mut attached: HashSet<usize> = HashSet::new();
    for (idx, node) in nodes.iter().enumerate() {
        if node.archived {
            continue;
        }
        let Some(pid) = node.parent_session_id.as_deref() else {
            continue;
        };
        let Some(&p_idx) = node_by_sid.get(pid) else {
            continue;
        };
        if p_idx == idx {
            continue;
        }
        let parent = &nodes[p_idx];
        if parent.archived || parent.parent_session_id.is_some() {
            continue;
        }
        let can_attach = if parent.in_now {
            true
        } else {
            !node.in_now && parent_visible_in_history(parent, valid_folders, now)
        };
        if can_attach {
            children_by_parent.entry(p_idx).or_default().push(idx);
            attached.insert(idx);
        }
    }

    for children in children_by_parent.values_mut() {
        children.sort_by_key(|&ci| !nodes[ci].in_now);
    }

    nodes
        .iter()
        .enumerate()
        .filter(|(idx, node)| !node.archived && !attached.contains(idx))
        .map(|(idx, _)| (idx, children_by_parent.remove(&idx).unwrap_or_default()))
        .collect()
}

/// Applies the agent filter chip to a level-1 branch `(parent, children)`.
fn filter_branch(
    branch: Branch,
    nodes: &[SessionNode],
    agent_filter: Option<&str>,
) -> Option<Branch> {
    let Some(wanted) = agent_filter else {
        return Some(branch);
    };
    let (parent_idx, children) = branch;
    if nodes[parent_idx].agent_id == wanted {
        return Some((parent_idx, children));
    }
    let matching: Vec<usize> = children
        .into_iter()
        .filter(|&ci| nodes[ci].agent_id == wanted)
        .collect();
    if matching.is_empty() {
        None
    } else {
        Some((parent_idx, matching))
    }
}

fn subagent_aggregate(nodes: &[SessionNode], children: &[usize]) -> AggregateStatus {
    let mut agg = AggregateStatus {
        subagent_count: children.len(),
        ..AggregateStatus::default()
    };
    for &ci in children {
        let child = &nodes[ci];
        agg.absorb_node(child);
        if child.in_now {
            agg.active_count += 1;
        } else {
            agg.history_count += 1;
        }
    }
    agg
}

fn folder_aggregate(
    nodes: &[SessionNode],
    active: &[&Branch],
    history: &[&Branch],
) -> (AggregateStatus, AggregateStatus) {
    let mut total = AggregateStatus {
        active_count: active.len(),
        history_count: history.len(),
        ..AggregateStatus::default()
    };
    for (p_idx, children) in active {
        total.absorb_node(&nodes[*p_idx]);
        let sub = subagent_aggregate(nodes, children);
        total.merge_flags(&sub);
        total.subagent_count += sub.subagent_count;
    }
    let mut hist = AggregateStatus {
        history_count: history.len(),
        ..AggregateStatus::default()
    };
    for (p_idx, children) in history {
        hist.absorb_node(&nodes[*p_idx]);
        let sub = subagent_aggregate(nodes, children);
        hist.merge_flags(&sub);
        hist.subagent_count += sub.subagent_count;
    }
    total.merge_flags(&hist);
    total.subagent_count += hist.subagent_count;
    (total, hist)
}

impl<'a> Projection<'a> {
    fn folder_of(&self, branch: &Branch) -> Option<&'a str> {
        effective_folder(&self.nodes[branch.0], &self.valid_folders)
    }

    /// Whether every word of the search is in the session's title, first prompt, agent or folder.
    fn matches(&self, index: usize, folder: Option<&str>) -> bool {
        let node = &self.nodes[index];
        let folder = folder.and_then(|id| self.folder_names.get(id).copied());
        let texts = [
            node.title.as_str(),
            node.prompt.as_deref().unwrap_or_default(),
            node.agent_id.as_str(),
            folder.unwrap_or_default(),
        ];
        matches_words(&texts, &self.opts.query)
    }

    /// A branch as the search leaves it: whole when its session matches, else as the way to the
    /// subagents that do.
    fn search_branch(&self, (parent, children): Branch) -> Option<Branch> {
        let folder = effective_folder(&self.nodes[parent], &self.valid_folders);
        if !self.searching || self.matches(parent, folder) {
            return Some((parent, children));
        }
        let matching: Vec<usize> = children
            .into_iter()
            .filter(|&child| self.matches(child, folder))
            .collect();
        (!matching.is_empty()).then_some((parent, matching))
    }

    fn emit_branch(&self, branch: &Branch, section: Section, rows: &mut Vec<PureRow>) {
        let (parent_index, children) = branch;
        let parent = &self.nodes[*parent_index];
        let folder_id = self.folder_of(branch);
        let in_folder = folder_id.is_some();
        let parent_key = parent_key_for(parent);
        let has_subagents = !children.is_empty();
        let collapsed =
            has_subagents && !self.searching && self.opts.collapsed_parents.contains(&parent_key);
        let parent_title = parent
            .parent_session_id
            .as_deref()
            .and_then(|id| self.title_by_sid.get(id))
            .map(|title| (*title).to_string());
        rows.push(PureRow {
            key: RowKey {
                section,
                id: parent.row_id.clone(),
            },
            kind: ConsoleRowKind::Session {
                folder_id: folder_id.map(str::to_string),
                parent_title,
                subagent_count: children.len(),
                subagents_collapsed: collapsed,
                subagent_aggregate: subagent_aggregate(self.nodes, children),
                in_folder,
                is_active: parent.in_now,
                parent_key: has_subagents.then(|| parent_key.clone()),
            },
            node_index: Some(*parent_index),
        });
        if collapsed {
            return;
        }
        for &child in children {
            let node = &self.nodes[child];
            rows.push(PureRow {
                key: RowKey {
                    section,
                    id: node.row_id.clone(),
                },
                kind: ConsoleRowKind::Subagent {
                    parent_key: parent_key.clone(),
                    folder_id: folder_id.map(str::to_string),
                    in_folder,
                    is_active: node.in_now,
                },
                node_index: Some(child),
            });
        }
    }

    /// "History (N)" at the end of a group and, open, its sessions.
    fn emit_history(
        &self,
        group: &str,
        section: Section,
        history: &[&Branch],
        aggregate: AggregateStatus,
        rows: &mut Vec<PureRow>,
    ) {
        if history.is_empty() {
            return;
        }
        let open = self.searching || self.opts.folder_history_open.contains(group);
        rows.push(PureRow {
            key: RowKey {
                section,
                id: RowId::FolderHistory(group.to_string()),
            },
            kind: ConsoleRowKind::FolderHistory {
                folder_id: group.to_string(),
                count: history.len(),
                open,
                aggregate,
            },
            node_index: None,
        });
        if open {
            for branch in history {
                self.emit_branch(branch, Section::FolderHistory, rows);
            }
        }
    }

    fn emit_folders(&self, branches: &[Branch], rows: &mut Vec<PureRow>) {
        let filtering = self.searching || self.opts.agent_filter.is_some();
        for folder in self.folders {
            let id = folder.id.as_str();
            let (active, history): (Vec<&Branch>, Vec<&Branch>) = branches
                .iter()
                .filter(|branch| self.folder_of(branch) == Some(id))
                .partition(|(parent, _)| self.nodes[*parent].in_now);
            if filtering
                && active.is_empty()
                && history.is_empty()
                && self.opts.editing_folder_id.as_deref() != Some(id)
            {
                continue;
            }
            let (aggregate, history_aggregate) = folder_aggregate(self.nodes, &active, &history);
            let collapsed = folder.collapsed && !self.searching;
            rows.push(PureRow {
                key: RowKey {
                    section: Section::Folders,
                    id: RowId::Folder(folder.id.clone()),
                },
                kind: ConsoleRowKind::Folder {
                    folder_id: folder.id.clone(),
                    name: folder.name.clone(),
                    collapsed,
                    aggregate,
                },
                node_index: None,
            });
            if collapsed {
                continue;
            }
            for branch in &active {
                self.emit_branch(branch, Section::Folders, rows);
            }
            self.emit_history(id, Section::Folders, &history, history_aggregate, rows);
        }
    }

    /// "Now": the active sessions in no folder, and the history of the last week (a search
    /// reaches further back). Its count and what its sessions tell when it is collapsed.
    fn emit_now(&self, branches: &[Branch], rows: &mut Vec<PureRow>) -> (usize, AggregateStatus) {
        let (active, history): (Vec<&Branch>, Vec<&Branch>) = branches
            .iter()
            .filter(|branch| self.folder_of(branch).is_none())
            .partition(|(parent, _)| self.nodes[*parent].in_now);
        let history: Vec<&Branch> = history
            .into_iter()
            .filter(|(parent, _)| self.searching || age(&self.nodes[*parent], self.now) < WEEK)
            .collect();
        let (aggregate, history_aggregate) = folder_aggregate(self.nodes, &active, &history);
        if self.opts.now_open || self.searching {
            for branch in &active {
                self.emit_branch(branch, Section::Now, rows);
            }
            self.emit_history(
                ROOT_HISTORY,
                Section::Now,
                &history,
                history_aggregate,
                rows,
            );
        }
        (active.len(), aggregate)
    }
}

/// Whether every word of `query` is somewhere in `texts`, whatever its case.
pub(crate) fn matches_words(texts: &[&str], query: &str) -> bool {
    let haystack = texts.join(" ").to_lowercase();
    query
        .split_whitespace()
        .all(|word| haystack.contains(&word.to_lowercase()))
}
