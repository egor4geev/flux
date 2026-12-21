use std::collections::{HashMap, HashSet};
use std::time::{Duration, SystemTime};

use crate::model::console::{
    AggregateStatus, ConsoleRowKind, PureRow, PureTree, RowId, RowKey, Section, SessionNode,
    TreeOptions,
};
use crate::model::history::ChatFolder;

/// How long "Recent" reaches back (12 hours).
pub(in crate::model::console) const RECENT: Duration = Duration::from_secs(12 * 60 * 60);

/// How long "This Week" reaches back (7 days).
pub(in crate::model::console) const WEEK: Duration = Duration::from_secs(7 * 24 * 60 * 60);

/// A level-1 session index paired with its attached level-2 subagent indices.
type Branch = (usize, Vec<usize>);

/// Projects folders and sessions into the flat list of console rows without GPUI.
pub(in crate::model::console) fn project_tree(
    folders: &[ChatFolder],
    nodes: &[SessionNode],
    opts: &TreeOptions,
    now: SystemTime,
) -> PureTree {
    let valid_folders: HashSet<&str> = folders.iter().map(|f| f.id.as_str()).collect();
    let folder_names: HashMap<&str, &str> = folders
        .iter()
        .map(|f| (f.id.as_str(), f.name.as_str()))
        .collect();
    let title_by_sid: HashMap<&str, &str> = nodes
        .iter()
        .filter_map(|node| Some((node.session_id.as_deref()?, node.title.as_str())))
        .collect();
    let branches: Vec<Branch> = build_branches(nodes, &valid_folders, now)
        .into_iter()
        .filter_map(|branch| filter_branch(branch, nodes, opts.agent_filter.as_deref()))
        .collect();

    let mut rows = Vec::new();
    emit_folders(
        folders,
        nodes,
        &branches,
        &valid_folders,
        &folder_names,
        &title_by_sid,
        opts,
        &mut rows,
    );
    let (total_active_count, now_aggregate, root_recent_count, root_week_count) =
        emit_root_sections(
            nodes,
            &branches,
            &valid_folders,
            &folder_names,
            &title_by_sid,
            opts,
            now,
            &mut rows,
        );
    let all_count = emit_all_section(
        nodes,
        &valid_folders,
        &folder_names,
        &title_by_sid,
        opts,
        &mut rows,
    );

    PureTree {
        rows,
        has_any_folders: !folders.is_empty(),
        total_active_count,
        now_aggregate,
        root_recent_count,
        root_week_count,
        all_count,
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

#[allow(clippy::too_many_arguments)]
fn emit_branch(
    branch: &Branch,
    section: Section,
    folder_id: Option<&str>,
    folder_name: Option<&str>,
    in_folder: bool,
    nodes: &[SessionNode],
    title_by_sid: &HashMap<&str, &str>,
    opts: &TreeOptions,
    rows: &mut Vec<PureRow>,
) {
    let (p_idx, children) = branch;
    let parent = &nodes[*p_idx];
    let p_key = parent_key_for(parent);
    let has_subs = !children.is_empty();
    let collapsed = has_subs && opts.collapsed_parents.contains(&p_key);
    let sub_agg = subagent_aggregate(nodes, children);
    let parent_title = parent
        .parent_session_id
        .as_deref()
        .and_then(|pid| title_by_sid.get(pid))
        .map(|s| (*s).to_string());

    rows.push(PureRow {
        key: RowKey {
            section,
            id: parent.row_id.clone(),
        },
        kind: ConsoleRowKind::Session {
            folder_id: folder_id.map(str::to_string),
            folder_name: folder_name.map(str::to_string),
            parent_title,
            subagent_count: children.len(),
            subagents_collapsed: collapsed,
            subagent_aggregate: sub_agg,
            in_folder,
            is_active: parent.in_now,
            parent_key: has_subs.then(|| p_key.clone()),
        },
        node_index: Some(*p_idx),
    });

    if !collapsed {
        for &ci in children {
            let child = &nodes[ci];
            rows.push(PureRow {
                key: RowKey {
                    section,
                    id: child.row_id.clone(),
                },
                kind: ConsoleRowKind::Subagent {
                    parent_key: p_key.clone(),
                    folder_id: folder_id.map(str::to_string),
                    in_folder,
                    is_active: child.in_now,
                },
                node_index: Some(ci),
            });
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn emit_folders(
    folders: &[ChatFolder],
    nodes: &[SessionNode],
    branches: &[Branch],
    valid_folders: &HashSet<&str>,
    folder_names: &HashMap<&str, &str>,
    title_by_sid: &HashMap<&str, &str>,
    opts: &TreeOptions,
    rows: &mut Vec<PureRow>,
) {
    for folder in folders {
        let fid = folder.id.as_str();
        let active: Vec<&Branch> = branches
            .iter()
            .filter(|(p, _)| {
                nodes[*p].in_now && effective_folder(&nodes[*p], valid_folders) == Some(fid)
            })
            .collect();
        let history: Vec<&Branch> = branches
            .iter()
            .filter(|(p, _)| {
                !nodes[*p].in_now && effective_folder(&nodes[*p], valid_folders) == Some(fid)
            })
            .collect();

        if opts.agent_filter.is_some()
            && active.is_empty()
            && history.is_empty()
            && opts.editing_folder_id.as_deref() != Some(fid)
        {
            continue;
        }
        let (aggregate, history_aggregate) = folder_aggregate(nodes, &active, &history);
        let fname = folder_names.get(fid).copied();
        rows.push(PureRow {
            key: RowKey {
                section: Section::Folders,
                id: RowId::Folder(folder.id.clone()),
            },
            kind: ConsoleRowKind::Folder {
                folder_id: folder.id.clone(),
                name: folder.name.clone(),
                collapsed: folder.collapsed,
                aggregate,
            },
            node_index: None,
        });
        if folder.collapsed {
            continue;
        }
        for branch in &active {
            emit_branch(
                branch,
                Section::Folders,
                Some(fid),
                fname,
                true,
                nodes,
                title_by_sid,
                opts,
                rows,
            );
        }
        if !history.is_empty() {
            let open = opts.folder_history_open.contains(fid);
            rows.push(PureRow {
                key: RowKey {
                    section: Section::Folders,
                    id: RowId::FolderHistory(folder.id.clone()),
                },
                kind: ConsoleRowKind::FolderHistory {
                    folder_id: folder.id.clone(),
                    count: history.len(),
                    open,
                    aggregate: history_aggregate,
                },
                node_index: None,
            });
            if open {
                for branch in &history {
                    emit_branch(
                        branch,
                        Section::FolderHistory,
                        Some(fid),
                        fname,
                        true,
                        nodes,
                        title_by_sid,
                        opts,
                        rows,
                    );
                }
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn emit_root_sections(
    nodes: &[SessionNode],
    branches: &[Branch],
    valid_folders: &HashSet<&str>,
    folder_names: &HashMap<&str, &str>,
    title_by_sid: &HashMap<&str, &str>,
    opts: &TreeOptions,
    now: SystemTime,
    rows: &mut Vec<PureRow>,
) -> (usize, AggregateStatus, usize, usize) {
    let mut all_now = Vec::new();
    let mut root_recent = Vec::new();
    let mut root_week = Vec::new();
    for branch in branches {
        let parent = &nodes[branch.0];
        let fid = effective_folder(parent, valid_folders);
        if parent.in_now {
            all_now.push((branch, fid));
        } else if fid.is_none() {
            let elapsed = age(parent, now);
            if elapsed < RECENT {
                root_recent.push(branch);
            } else if elapsed < WEEK {
                root_week.push(branch);
            }
        }
    }
    let now_refs: Vec<&Branch> = all_now.iter().map(|(b, _)| *b).collect();
    let (now_aggregate, _) = folder_aggregate(nodes, &now_refs, &[]);
    if opts.now_open {
        for (branch, fid) in &all_now {
            let fname = fid.and_then(|id| folder_names.get(id).copied());
            emit_branch(
                branch,
                Section::Now,
                *fid,
                fname,
                false,
                nodes,
                title_by_sid,
                opts,
                rows,
            );
        }
    }
    if opts.recent_open {
        for branch in &root_recent {
            emit_branch(
                branch,
                Section::Recent,
                None,
                None,
                false,
                nodes,
                title_by_sid,
                opts,
                rows,
            );
        }
    }
    if opts.week_open {
        for branch in &root_week {
            emit_branch(
                branch,
                Section::Week,
                None,
                None,
                false,
                nodes,
                title_by_sid,
                opts,
                rows,
            );
        }
    }
    (
        all_now.len(),
        now_aggregate,
        root_recent.len(),
        root_week.len(),
    )
}

fn emit_all_section(
    nodes: &[SessionNode],
    valid_folders: &HashSet<&str>,
    folder_names: &HashMap<&str, &str>,
    title_by_sid: &HashMap<&str, &str>,
    opts: &TreeOptions,
    rows: &mut Vec<PureRow>,
) -> usize {
    let mut eligible: Vec<(usize, &str, Option<&str>, Option<&str>)> = nodes
        .iter()
        .enumerate()
        .filter_map(|(idx, node)| {
            let sid = node.session_id.as_deref()?;
            if let Some(wanted) = opts.agent_filter.as_deref()
                && node.agent_id != wanted
            {
                return None;
            }
            if !opts.show_archived && node.archived {
                return None;
            }
            let fid = effective_folder(node, valid_folders);
            let fname = fid.and_then(|id| folder_names.get(id).copied());
            Some((idx, sid, fid, fname))
        })
        .collect();
    let count = eligible.len();
    if !opts.all_open {
        return count;
    }
    eligible.sort_by(|(a, ..), (b, ..)| nodes[*b].modified.cmp(&nodes[*a].modified));
    for (idx, sid, fid, fname) in eligible {
        let node = &nodes[idx];
        if !matches_query(&node.title, node.prompt.as_deref(), fname, &opts.query) {
            continue;
        }
        let parent_title = node
            .parent_session_id
            .as_deref()
            .and_then(|pid| title_by_sid.get(pid))
            .map(|s| (*s).to_string());
        rows.push(PureRow {
            key: RowKey {
                section: Section::All,
                id: RowId::Saved(sid.to_string()),
            },
            kind: ConsoleRowKind::Session {
                folder_id: fid.map(str::to_string),
                folder_name: fname.map(str::to_string),
                parent_title,
                subagent_count: 0,
                subagents_collapsed: false,
                subagent_aggregate: AggregateStatus::default(),
                in_folder: false,
                is_active: node.in_now,
                parent_key: None,
            },
            node_index: Some(idx),
        });
    }
    count
}

fn matches_query(
    title: &str,
    prompt: Option<&str>,
    folder_name: Option<&str>,
    query: &str,
) -> bool {
    let trimmed = query.trim();
    if trimmed.is_empty() {
        return true;
    }
    let haystack = format!(
        "{} {} {}",
        title.to_lowercase(),
        prompt.unwrap_or_default().to_lowercase(),
        folder_name.unwrap_or_default().to_lowercase()
    );
    trimmed
        .split_whitespace()
        .all(|word| haystack.contains(&word.to_lowercase()))
}
