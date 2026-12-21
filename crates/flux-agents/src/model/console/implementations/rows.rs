use std::collections::{HashMap, HashSet};
use std::time::SystemTime;

use flux_agent::{PendingKind, SavedSession};
use gpui::{App, Entity};

use crate::api::SessionRef;
use crate::model::console::{
    ProjectedRow, RECENT, RowId, Section, SessionNode, TreeOptions, TreeProjection, project_tree,
};
use crate::model::store::{AgentStore, ConsoleItem};
use crate::session::AgentSession;
use crate::status::{self, GlanceState};

/// The names of a row in its group: a saved session by its id, a live one by its entity and its
/// id once it has one — a session resumed in place, or one that has just got its id, is the
/// same row.
pub(crate) fn row_names(row: &ProjectedRow, cx: &App) -> Vec<(Section, RowId)> {
    let section = row.key.section;
    let mut names = vec![(section, row.key.id.clone())];
    if let Some(SessionRef::Live(session)) = &row.item
        && let Some(id) = session.read(cx).session_id()
    {
        names.push((section, RowId::Saved(id.to_string())));
    }
    names
}

/// Projects the full console tree (folders, active sessions, nested subagents, history, and All)
/// from `store`.
pub(crate) fn build_console_tree(
    store: &AgentStore,
    cx: &App,
    opts: &TreeOptions,
) -> TreeProjection {
    let saved_opt = store.saved_sessions();
    let saved_list = saved_opt.unwrap_or_default();
    let saved_by_id: HashMap<&str, &SavedSession> = saved_list
        .iter()
        .map(|saved| (saved.id.as_str(), saved))
        .collect();

    let (nodes, session_refs) = collect_nodes(store, saved_list, &saved_by_id, cx);
    let mut effective_opts = opts.clone();
    if saved_opt.is_none() {
        effective_opts.all_open = false;
    }
    let pure = project_tree(store.folders(), &nodes, &effective_opts, SystemTime::now());
    let rows = pure
        .rows
        .into_iter()
        .map(|row| {
            let item = if row.key.section == Section::All {
                match &row.key.id {
                    RowId::Saved(sid) => saved_by_id
                        .get(sid.as_str())
                        .map(|saved| SessionRef::Saved((*saved).clone()))
                        .or_else(|| row.node_index.map(|idx| session_refs[idx].clone())),
                    _ => row.node_index.map(|idx| session_refs[idx].clone()),
                }
            } else {
                row.node_index.map(|idx| session_refs[idx].clone())
            };
            ProjectedRow {
                key: row.key,
                kind: row.kind,
                item,
            }
        })
        .collect();

    TreeProjection {
        rows,
        has_any_folders: pure.has_any_folders,
        total_active_count: pure.total_active_count,
        root_now_count: pure.root_now_count,
        root_recent_count: pure.root_recent_count,
        root_week_count: pure.root_week_count,
        all_count: saved_opt.map(|_| pure.all_count),
    }
}

fn live_session_node(
    store: &AgentStore,
    session: &Entity<AgentSession>,
    saved_by_id: &HashMap<&str, &SavedSession>,
    now: SystemTime,
    cx: &App,
) -> SessionNode {
    let entity_id = session.entity_id();
    let read = session.read(cx);
    let model = read.model();
    let glance = status::glance(model);
    let waiting_permission = model.pending.iter().any(|p| {
        matches!(
            p.kind,
            PendingKind::Tool | PendingKind::Edit(_) | PendingKind::Plan { .. }
        )
    });
    let waiting_question = model
        .pending
        .iter()
        .any(|p| matches!(p.kind, PendingKind::Questions(_)));
    let sid = read.session_id().map(str::to_string);
    let agent_id = read.agent_id().as_str().to_string();
    let title = read.title().to_string();
    let parent_direct = read.parent_session_id().map(str::to_string);
    let matched_saved = sid.as_deref().and_then(|id| saved_by_id.get(id).copied());
    let modified = store
        .last_worked(session, cx)
        .or_else(|| matched_saved.map(|s| s.modified))
        .unwrap_or(now);
    SessionNode {
        row_id: RowId::Live(entity_id),
        session_id: sid,
        agent_id,
        title,
        prompt: matched_saved.and_then(|s| s.prompt.clone()),
        modified,
        in_now: true,
        archived: false,
        folder_id: store.folder_of_live(session, cx).map(str::to_string),
        parent_session_id: store
            .parent_of_live(session, cx)
            .map(str::to_string)
            .or(parent_direct),
        is_working: glance.is_live(),
        waiting_permission,
        waiting_question,
        unseen: store.is_unseen(entity_id) && glance.state == GlanceState::Idle,
    }
}

fn saved_session_node(store: &AgentStore, saved: &SavedSession, in_now: bool) -> SessionNode {
    SessionNode {
        row_id: RowId::Saved(saved.id.clone()),
        session_id: Some(saved.id.clone()),
        agent_id: saved.agent_id.as_str().to_string(),
        title: saved.title.clone(),
        prompt: saved.prompt.clone(),
        modified: saved.modified,
        in_now,
        archived: store.is_archived(&saved.id),
        folder_id: store.folder_of_session(&saved.id).map(str::to_string),
        parent_session_id: store.parent_of_session(&saved.id).map(str::to_string),
        is_working: false,
        waiting_permission: false,
        waiting_question: false,
        unseen: false,
    }
}

fn collect_nodes(
    store: &AgentStore,
    saved_list: &[SavedSession],
    saved_by_id: &HashMap<&str, &SavedSession>,
    cx: &App,
) -> (Vec<SessionNode>, Vec<SessionRef>) {
    let now = SystemTime::now();
    let mut in_now: HashSet<String> = HashSet::new();
    let mut nodes = Vec::new();
    let mut refs = Vec::new();

    for item in store.console(cx) {
        match item {
            ConsoleItem::Live(session) => {
                let node = live_session_node(store, &session, saved_by_id, now, cx);
                if let Some(id) = &node.session_id {
                    in_now.insert(id.clone());
                }
                nodes.push(node);
                refs.push(SessionRef::Live(session));
            }
            ConsoleItem::Unloaded(saved) => {
                in_now.insert(saved.id.clone());
                nodes.push(saved_session_node(store, &saved, true));
                refs.push(SessionRef::Saved(saved));
            }
        }
    }

    for saved in saved_list {
        if in_now.contains(&saved.id) {
            continue;
        }
        nodes.push(saved_session_node(store, saved, false));
        refs.push(SessionRef::Saved(saved.clone()));
    }

    (nodes, refs)
}

/// Counts sessions for the filter chips across Now + Recent (all folders and subagents).
pub(crate) fn agent_counts(store: &AgentStore, cx: &App) -> (HashMap<String, usize>, usize) {
    let now_items = store.console(cx);
    let mut in_now: HashSet<String> = HashSet::new();
    let mut counts: HashMap<String, usize> = HashMap::new();
    let mut total = 0usize;
    for item in &now_items {
        let aid = match item {
            ConsoleItem::Live(session) => {
                if let Some(id) = session.read(cx).session_id() {
                    in_now.insert(id.to_string());
                }
                session.read(cx).agent_id().as_str().to_string()
            }
            ConsoleItem::Unloaded(saved) => {
                in_now.insert(saved.id.clone());
                saved.agent_id.as_str().to_string()
            }
        };
        *counts.entry(aid).or_default() += 1;
        total += 1;
    }
    let now = SystemTime::now();
    for saved in store.saved_sessions().unwrap_or_default() {
        if in_now.contains(&saved.id) || store.is_archived(&saved.id) {
            continue;
        }
        let elapsed = now.duration_since(saved.modified).unwrap_or_default();
        if elapsed < RECENT {
            *counts
                .entry(saved.agent_id.as_str().to_string())
                .or_default() += 1;
            total += 1;
        }
    }
    (counts, total)
}
