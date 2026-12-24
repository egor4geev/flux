use std::time::{Duration, SystemTime};

use gpui::EntityId;

use crate::model::console::{
    ConsoleRowKind, PureRow, ROOT_HISTORY, RowId, RowKey, Section, SessionNode, TreeOptions,
    next_selected_for_live_session, project_tree,
};
use crate::model::history::ChatFolder;

fn folder(id: &str, name: &str, collapsed: bool) -> ChatFolder {
    ChatFolder {
        id: id.into(),
        name: name.into(),
        collapsed,
    }
}

fn node(id: &str, agent: &str, hours_ago: u64, now: SystemTime) -> SessionNode {
    SessionNode {
        row_id: RowId::Saved(id.into()),
        session_id: Some(id.into()),
        agent_id: agent.into(),
        title: format!("Title {id}"),
        prompt: Some(format!("Prompt {id}")),
        modified: now - Duration::from_secs(hours_ago * 3600),
        in_now: false,
        archived: false,
        folder_id: None,
        parent_session_id: None,
        is_working: false,
        waiting_permission: false,
        waiting_question: false,
        unseen: false,
    }
}

fn live_node(eid: u64, sid: &str, agent: &str, now: SystemTime) -> SessionNode {
    let mut n = node(sid, agent, 0, now);
    n.row_id = RowId::Live(EntityId::from(eid));
    n.in_now = true;
    n
}

fn default_opts() -> TreeOptions {
    TreeOptions {
        now_open: true,
        ..TreeOptions::default()
    }
}

#[test]
fn projects_folders_active_nested_subagents_and_collapsible_folder_history() {
    let now = SystemTime::now();
    let folders = vec![folder("f1", "Backend", false), folder("f2", "Empty", false)];
    let mut p_active = live_node(1, "p1", "claude", now);
    p_active.folder_id = Some("f1".into());
    let mut sub_active = live_node(2, "c1", "gemini", now);
    sub_active.folder_id = Some("f1".into());
    sub_active.parent_session_id = Some("p1".into());
    let mut sub_closed = node("c2", "claude", 1, now);
    sub_closed.folder_id = Some("f1".into());
    sub_closed.parent_session_id = Some("p1".into());

    let mut p_hist = node("h1", "claude", 2, now);
    p_hist.folder_id = Some("f1".into());
    let mut h_sub = node("h1-sub", "gemini", 2, now);
    h_sub.folder_id = Some("f1".into());
    h_sub.parent_session_id = Some("h1".into());

    let nodes = vec![p_active, sub_closed, sub_active, p_hist, h_sub];
    let mut opts = default_opts();

    // History closed by default; a session of a folder isn't repeated in "Now".
    let tree = project_tree(&folders, &nodes, &opts, now);
    assert!(tree.has_any_folders);
    assert_eq!(tree.now_count, 0);
    let keys: Vec<(Section, RowId)> = tree
        .rows
        .iter()
        .map(|r| (r.key.section, r.key.id.clone()))
        .collect();
    assert_eq!(
        keys,
        vec![
            (Section::Folders, RowId::Folder("f1".into())),
            (Section::Folders, RowId::Live(EntityId::from(1))),
            // Active subagent ordered before closed subagent under active parent!
            (Section::Folders, RowId::Live(EntityId::from(2))),
            (Section::Folders, RowId::Saved("c2".into())),
            (Section::Folders, RowId::FolderHistory("f1".into())),
            (Section::Folders, RowId::Folder("f2".into())),
        ]
    );
    // Closed subagent under active parent inside folder has is_active == false.
    assert!(matches!(
        &tree.rows[3].kind,
        ConsoleRowKind::Subagent {
            in_folder: true,
            is_active: false,
            ..
        }
    ));

    // Open folder history: h1 and h1-sub appear under Section::FolderHistory.
    opts.folder_history_open.insert("f1".into());
    let tree_open = project_tree(&folders, &nodes, &opts, now);
    let open_ids: Vec<(Section, RowId)> = tree_open
        .rows
        .iter()
        .map(|r| (r.key.section, r.key.id.clone()))
        .collect();
    assert_eq!(
        open_ids,
        vec![
            (Section::Folders, RowId::Folder("f1".into())),
            (Section::Folders, RowId::Live(EntityId::from(1))),
            (Section::Folders, RowId::Live(EntityId::from(2))),
            (Section::Folders, RowId::Saved("c2".into())),
            (Section::Folders, RowId::FolderHistory("f1".into())),
            (Section::FolderHistory, RowId::Saved("h1".into())),
            (Section::FolderHistory, RowId::Saved("h1-sub".into())),
            (Section::Folders, RowId::Folder("f2".into())),
        ]
    );
}

#[test]
fn the_history_of_now_does_not_repeat_the_folders_one() {
    let now = SystemTime::now();
    let folders = vec![folder("f1", "API", false)];
    let mut f_recent = node("f-rec", "claude", 1, now);
    f_recent.folder_id = Some("f1".into());

    let r_now = live_node(1, "r-now", "claude", now);
    let mut r_now_sub = live_node(2, "r-now-sub", "gemini", now);
    r_now_sub.parent_session_id = Some("r-now".into());

    let r_recent = node("r-rec", "claude", 3, now);
    let mut r_recent_sub = node("r-rec-sub", "claude", 3, now);
    r_recent_sub.parent_session_id = Some("r-rec".into());

    let r_week = node("r-week", "codex", 36, now);
    let r_old = node("r-old", "claude", 24 * 10, now);

    let nodes = vec![
        f_recent,
        r_now,
        r_now_sub,
        r_recent,
        r_recent_sub,
        r_week,
        r_old,
    ];
    let mut opts = default_opts();
    opts.folder_history_open.insert(ROOT_HISTORY.into());
    let tree = project_tree(&folders, &nodes, &opts, now);

    assert_eq!(tree.now_count, 1);
    let keys: Vec<(Section, RowId)> = tree
        .rows
        .iter()
        .map(|r| (r.key.section, r.key.id.clone()))
        .collect();
    assert_eq!(
        keys,
        vec![
            (Section::Folders, RowId::Folder("f1".into())),
            (Section::Folders, RowId::FolderHistory("f1".into())),
            (Section::Now, RowId::Live(EntityId::from(1))),
            (Section::Now, RowId::Live(EntityId::from(2))),
            (Section::Now, RowId::FolderHistory(ROOT_HISTORY.into())),
            (Section::FolderHistory, RowId::Saved("r-rec".into())),
            (Section::FolderHistory, RowId::Saved("r-rec-sub".into())),
            (Section::FolderHistory, RowId::Saved("r-week".into())),
        ]
    );
}

#[test]
fn aggregate_status_bubbles_from_active_chats_and_subagents_to_parent_and_folder() {
    let now = SystemTime::now();
    let folders = vec![folder("f1", "Core", true)];
    let mut parent = live_node(1, "p1", "claude", now);
    parent.folder_id = Some("f1".into());
    parent.unseen = true;

    let mut sub_perm = live_node(2, "c1", "gemini", now);
    sub_perm.folder_id = Some("f1".into());
    sub_perm.parent_session_id = Some("p1".into());
    sub_perm.waiting_permission = true;

    let mut sub_work = live_node(3, "c2", "claude", now);
    sub_work.folder_id = Some("f1".into());
    sub_work.parent_session_id = Some("p1".into());
    sub_work.is_working = true;

    let mut sub_q = live_node(4, "c3", "codex", now);
    sub_q.folder_id = Some("f1".into());
    sub_q.parent_session_id = Some("p1".into());
    sub_q.waiting_question = true;

    let mut closed = node("h1", "claude", 2, now);
    closed.folder_id = Some("f1".into());

    let nodes = vec![parent, sub_perm, sub_work, sub_q, closed];
    let mut opts = TreeOptions {
        now_open: false,
        ..TreeOptions::default()
    };
    opts.collapsed_parents.insert("p1".into());

    // A collapsed folder receives all bubbled flags and counts.
    let collapsed_tree = project_tree(&folders, &nodes, &opts, now);
    assert_eq!(collapsed_tree.rows.len(), 1);
    assert_eq!(collapsed_tree.now_count, 0);
    match &collapsed_tree.rows[0].kind {
        ConsoleRowKind::Folder {
            collapsed,
            aggregate,
            ..
        } => {
            assert!(*collapsed);
            assert!(aggregate.any_working);
            assert!(aggregate.any_waiting_permission);
            assert!(aggregate.any_waiting_question);
            assert!(aggregate.any_unseen);
            assert_eq!(aggregate.active_count, 1);
            assert_eq!(aggregate.history_count, 1);
            assert_eq!(aggregate.subagent_count, 3);
        }
        other => panic!("expected Folder row, got {other:?}"),
    }

    // Expanded folder with collapsed parent bubbles subagent flags onto parent row.
    let expanded_folders = vec![folder("f1", "Core", false)];
    let expanded_tree = project_tree(&expanded_folders, &nodes, &opts, now);
    assert_eq!(expanded_tree.rows.len(), 3); // Folder, Parent (subagents hidden), FolderHistory
    match &expanded_tree.rows[1].kind {
        ConsoleRowKind::Session {
            subagent_count,
            subagents_collapsed,
            subagent_aggregate,
            ..
        } => {
            assert_eq!(*subagent_count, 3);
            assert!(*subagents_collapsed);
            assert!(subagent_aggregate.any_working);
            assert!(subagent_aggregate.any_waiting_permission);
            assert!(subagent_aggregate.any_waiting_question);
            assert!(!subagent_aggregate.any_unseen);
        }
        other => panic!("expected Session row, got {other:?}"),
    }
}

#[test]
fn now_holds_the_history_of_a_week_and_tells_its_state_collapsed() {
    let now = SystemTime::now();
    let mut waiting = live_node(1, "p1", "claude", now);
    waiting.waiting_question = true;
    let nodes = vec![
        waiting,
        node("today", "claude", 2, now),
        node("week", "gemini", 5 * 24, now),
        node("old", "claude", 8 * 24, now),
    ];
    let ids = |opts: &TreeOptions| -> Vec<RowId> {
        project_tree(&[], &nodes, opts, now)
            .rows
            .into_iter()
            .map(|row| row.key.id)
            .collect()
    };
    let live = RowId::Live(EntityId::from(1));
    let history = RowId::FolderHistory(ROOT_HISTORY.into());
    let mut opts = default_opts();
    assert_eq!(ids(&opts), vec![live.clone(), history.clone()]);
    opts.folder_history_open.insert(ROOT_HISTORY.into());
    let (today, week) = (RowId::Saved("today".into()), RowId::Saved("week".into()));
    assert_eq!(ids(&opts), vec![live, history, today, week]);

    opts.now_open = false;
    let collapsed = project_tree(&[], &nodes, &opts, now);
    assert!(collapsed.rows.is_empty());
    assert_eq!(collapsed.now_count, 1);
    assert!(collapsed.now_aggregate.any_waiting_question);
}

#[test]
fn a_search_finds_what_is_collapsed_and_old_but_not_the_archived() {
    let now = SystemTime::now();
    let folders = vec![folder("f1", "Payments", true), folder("f2", "Other", false)];
    let mut parent = node("p1", "claude", 1, now);
    parent.title = "Stripe checkout".into();
    parent.folder_id = Some("f1".into());
    let mut child = node("c1", "gemini", 2, now);
    child.title = "Webhook verifier".into();
    child.folder_id = Some("f1".into());
    child.parent_session_id = Some("p1".into());
    let mut old = node("old", "claude", 30 * 24, now);
    old.title = "Webhook docs".into();
    let mut archived = node("arch", "claude", 3, now);
    archived.title = "Webhook archive".into();
    archived.archived = true;
    let nodes = vec![parent, child, old, archived];
    let found = |query: &str| -> Vec<RowId> {
        let opts = TreeOptions {
            query: query.into(),
            ..TreeOptions::default()
        };
        project_tree(&folders, &nodes, &opts, now)
            .rows
            .into_iter()
            .filter(|row| row.node_index.is_some())
            .map(|row| row.key.id)
            .collect()
    };
    let saved = |id: &str| RowId::Saved(id.into());
    // The subagent comes with its session above it.
    assert_eq!(
        found("webhook"),
        vec![saved("p1"), saved("c1"), saved("old")]
    );
    // The folder's name finds what is in it.
    assert_eq!(found("PAYMENTS"), vec![saved("p1"), saved("c1")]);
    assert_eq!(found("webhook gemini"), vec![saved("p1"), saved("c1")]);
    assert_eq!(found("nothing"), Vec::<RowId>::new());
}

#[test]
fn agent_filter_preserves_parent_anchor_for_matching_subagent_and_hides_empty_folders() {
    let now = SystemTime::now();
    let folders = vec![
        folder("f1", "Mixed", false),
        folder("f2", "ClaudeOnly", false),
        folder("f3", "Editing", false),
    ];
    let mut p_claude = live_node(1, "p1", "claude", now);
    p_claude.folder_id = Some("f1".into());
    let mut sub_gemini = live_node(2, "c1", "gemini", now);
    sub_gemini.folder_id = Some("f1".into());
    sub_gemini.parent_session_id = Some("p1".into());
    let mut sub_codex = live_node(3, "c2", "codex", now);
    sub_codex.folder_id = Some("f1".into());
    sub_codex.parent_session_id = Some("p1".into());

    let mut f2_claude = live_node(4, "p2", "claude", now);
    f2_claude.folder_id = Some("f2".into());

    let nodes = vec![p_claude, sub_gemini, sub_codex, f2_claude];

    // Filtering by "gemini": keeps f1 (with p1 as anchor + only c1), hides f2, keeps f3 (being edited).
    let opts_gemini = TreeOptions {
        agent_filter: Some("gemini".into()),
        editing_folder_id: Some("f3".into()),
        ..default_opts()
    };
    let tree_g = project_tree(&folders, &nodes, &opts_gemini, now);
    let keys_g: Vec<(Section, RowId)> = tree_g
        .rows
        .iter()
        .map(|r| (r.key.section, r.key.id.clone()))
        .collect();
    assert_eq!(
        keys_g,
        vec![
            (Section::Folders, RowId::Folder("f1".into())),
            (Section::Folders, RowId::Live(EntityId::from(1))),
            (Section::Folders, RowId::Live(EntityId::from(2))),
            (Section::Folders, RowId::Folder("f3".into())),
        ]
    );

    // Filtering by "claude": parent matches, so keeps parent AND all its children (c1 + c2).
    let opts_claude = TreeOptions {
        agent_filter: Some("claude".into()),
        ..default_opts()
    };
    let tree_c = project_tree(&folders, &nodes, &opts_claude, now);
    let keys_c: Vec<(Section, RowId)> = tree_c
        .rows
        .iter()
        .map(|r| (r.key.section, r.key.id.clone()))
        .collect();
    assert_eq!(
        keys_c,
        vec![
            (Section::Folders, RowId::Folder("f1".into())),
            (Section::Folders, RowId::Live(EntityId::from(1))),
            (Section::Folders, RowId::Live(EntityId::from(2))),
            (Section::Folders, RowId::Live(EntityId::from(3))),
            (Section::Folders, RowId::Folder("f2".into())),
            (Section::Folders, RowId::Live(EntityId::from(4))),
        ]
    );
}

#[test]
fn orphaned_active_subagent_stays_visible_with_parent_title() {
    let now = SystemTime::now();
    // Case 1: Parent is closed while subagent is still active in Now.
    let mut closed_parent = node("p1", "claude", 1, now);
    closed_parent.title = "Closed Parent".into();
    let mut active_sub = live_node(10, "c1", "gemini", now);
    active_sub.parent_session_id = Some("p1".into());

    // Case 2: Parent was deleted (not present in nodes at all).
    let mut missing_parent_sub = live_node(11, "c2", "claude", now);
    missing_parent_sub.parent_session_id = Some("gone".into());

    // Case 3: Parent was archived while subagent is still active.
    let mut archived_parent = node("p-arch", "claude", 2, now);
    archived_parent.title = "Archived Parent".into();
    archived_parent.archived = true;
    let mut arch_sub = live_node(12, "c3", "codex", now);
    arch_sub.parent_session_id = Some("p-arch".into());

    let nodes = vec![
        closed_parent,
        active_sub,
        missing_parent_sub,
        archived_parent,
        arch_sub,
    ];
    let tree = project_tree(&[], &nodes, &default_opts(), now);

    assert_eq!(tree.now_count, 3);
    let now_rows: Vec<&PureRow> = tree
        .rows
        .iter()
        .filter(|r| matches!(r.kind, ConsoleRowKind::Session { .. }))
        .collect();
    assert_eq!(now_rows.len(), 3);
    assert!(matches!(
        &now_rows[0].kind,
        ConsoleRowKind::Session {
            parent_title: Some(title),
            ..
        } if title == "Closed Parent"
    ));
    assert!(matches!(
        &now_rows[1].kind,
        ConsoleRowKind::Session {
            parent_title: None,
            ..
        }
    ));
    assert!(matches!(
        &now_rows[2].kind,
        ConsoleRowKind::Session {
            parent_title: Some(title),
            ..
        } if title == "Archived Parent"
    ));
}

#[test]
fn switching_tabs_selects_the_chat_where_it_is() {
    let now = SystemTime::now();
    let session = EntityId::from(42);
    let keys = |folder_id: Option<&str>, collapsed: bool, now_open: bool| -> Vec<RowKey> {
        let mut chat = live_node(42, "s42", "claude", now);
        chat.folder_id = folder_id.map(str::to_string);
        let opts = TreeOptions {
            now_open,
            ..default_opts()
        };
        project_tree(&[folder("f1", "Work", collapsed)], &[chat], &opts, now)
            .rows
            .into_iter()
            .map(|row| row.key)
            .collect()
    };
    let selected = |section| {
        Some(RowKey {
            section,
            id: RowId::Live(session),
        })
    };
    let select = |keys: &[RowKey]| next_selected_for_live_session(None, keys, session);
    assert_eq!(select(&keys(None, true, true)), selected(Section::Now));
    assert_eq!(
        select(&keys(Some("f1"), false, false)),
        selected(Section::Folders)
    );
    // Out of sight in a collapsed group.
    assert_eq!(select(&keys(Some("f1"), true, true)), None);
    assert_eq!(select(&keys(None, true, false)), None);
}
