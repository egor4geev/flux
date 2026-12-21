use std::time::{Duration, SystemTime};

use gpui::EntityId;

use crate::model::console::{
    ConsoleRowKind, PureRow, RowId, RowKey, Section, SessionNode, TreeOptions,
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
        recent_open: true,
        week_open: true,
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

    // History closed by default; "Now" open and lists all active sessions with folder tags.
    let tree = project_tree(&folders, &nodes, &opts, now);
    assert!(tree.has_any_folders);
    assert_eq!(tree.total_active_count, 1);
    assert_eq!(tree.root_recent_count, 0);
    assert_eq!(tree.root_week_count, 0);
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
            (Section::Now, RowId::Live(EntityId::from(1))),
            (Section::Now, RowId::Live(EntityId::from(2))),
            (Section::Now, RowId::Saved("c2".into())),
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
    // Same active session inside "Now" carries its folder pill metadata and in_folder == false.
    assert!(matches!(
        &tree.rows[6].kind,
        ConsoleRowKind::Session {
            in_folder: false,
            is_active: true,
            folder_name: Some(name),
            ..
        } if name == "Backend"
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
            (Section::Now, RowId::Live(EntityId::from(1))),
            (Section::Now, RowId::Live(EntityId::from(2))),
            (Section::Now, RowId::Saved("c2".into())),
        ]
    );
}

#[test]
fn unfoldered_root_sections_do_not_duplicate_foldered_history() {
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
    let tree = project_tree(&folders, &nodes, &default_opts(), now);

    assert_eq!(tree.total_active_count, 1);
    assert_eq!(tree.root_recent_count, 1);
    assert_eq!(tree.root_week_count, 1);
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
            (Section::Recent, RowId::Saved("r-rec".into())),
            (Section::Recent, RowId::Saved("r-rec-sub".into())),
            (Section::Week, RowId::Saved("r-week".into())),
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
        recent_open: true,
        week_open: true,
        ..TreeOptions::default()
    };
    opts.collapsed_parents.insert("p1".into());

    // Collapsed folder AND collapsed "Now" both receive all bubbled flags and counts.
    let collapsed_tree = project_tree(&folders, &nodes, &opts, now);
    assert_eq!(collapsed_tree.rows.len(), 1);
    assert_eq!(collapsed_tree.total_active_count, 1);
    assert!(collapsed_tree.now_aggregate.any_working);
    assert!(collapsed_tree.now_aggregate.any_waiting_permission);
    assert!(collapsed_tree.now_aggregate.any_waiting_question);
    assert!(collapsed_tree.now_aggregate.any_unseen);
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
fn all_section_shows_folder_and_parent_tags_matches_query_and_respects_archived() {
    let now = SystemTime::now();
    let folders = vec![folder("f1", "Payments", false)];
    let mut p1 = node("p1", "claude", 1, now);
    p1.title = "Stripe checkout".into();
    p1.folder_id = Some("f1".into());

    let mut c1 = node("c1", "gemini", 2, now);
    c1.title = "Webhook verifier".into();
    c1.folder_id = Some("f1".into());
    c1.parent_session_id = Some("p1".into());

    let mut archived = node("arch", "claude", 3, now);
    archived.title = "Legacy billing".into();
    archived.folder_id = Some("f1".into());
    archived.archived = true;

    let nodes = vec![p1, c1, archived];
    let mut opts = TreeOptions {
        all_open: true,
        query: "payments".into(),
        ..TreeOptions::default()
    };

    // Matches folder name, hides archived by default.
    let tree = project_tree(&folders, &nodes, &opts, now);
    assert_eq!(tree.all_count, 2);
    let all_rows: Vec<&PureRow> = tree
        .rows
        .iter()
        .filter(|r| r.key.section == Section::All)
        .collect();
    assert_eq!(all_rows.len(), 2);
    match &all_rows[1].kind {
        ConsoleRowKind::Session {
            folder_name,
            parent_title,
            ..
        } => {
            assert_eq!(folder_name.as_deref(), Some("Payments"));
            assert_eq!(parent_title.as_deref(), Some("Stripe checkout"));
        }
        other => panic!("expected Session row in All, got {other:?}"),
    }

    // Enabling show_archived includes archived session in count and query match.
    opts.show_archived = true;
    opts.query = "payments legacy".into();
    let arch_tree = project_tree(&folders, &nodes, &opts, now);
    assert_eq!(arch_tree.all_count, 3);
    let all_ids: Vec<RowId> = arch_tree
        .rows
        .iter()
        .filter(|r| r.key.section == Section::All)
        .map(|r| r.key.id.clone())
        .collect();
    assert_eq!(all_ids, vec![RowId::Saved("arch".into())]);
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
            (Section::Now, RowId::Live(EntityId::from(1))),
            (Section::Now, RowId::Live(EntityId::from(2))),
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
            (Section::Now, RowId::Live(EntityId::from(1))),
            (Section::Now, RowId::Live(EntityId::from(2))),
            (Section::Now, RowId::Live(EntityId::from(3))),
            (Section::Now, RowId::Live(EntityId::from(4))),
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

    assert_eq!(tree.total_active_count, 3);
    let now_rows: Vec<&PureRow> = tree
        .rows
        .iter()
        .filter(|r| r.key.section == Section::Now)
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
fn switching_tabs_selects_active_chat_in_now_or_expanded_folder_fallback() {
    let now = SystemTime::now();
    let eid = EntityId::from(42);
    let mut chat = live_node(42, "s42", "claude", now);
    chat.folder_id = Some("f1".into());
    let nodes = vec![chat];

    // With "Now" open and folder collapsed, the active session is still selectable in "Now".
    let now_open_collapsed_folder =
        project_tree(&[folder("f1", "Work", true)], &nodes, &default_opts(), now);
    let keys: Vec<RowKey> = now_open_collapsed_folder
        .rows
        .iter()
        .map(|r| r.key.clone())
        .collect();
    assert_eq!(
        next_selected_for_live_session(None, &keys, eid),
        Some(RowKey {
            section: Section::Now,
            id: RowId::Live(eid),
        })
    );

    // With "Now" collapsed, selection falls back to the expanded folder row, and stays None when
    // both "Now" and the folder are collapsed.
    let now_closed = TreeOptions {
        now_open: false,
        ..default_opts()
    };
    let expanded = project_tree(&[folder("f1", "Work", false)], &nodes, &now_closed, now);
    let folder_keys: Vec<RowKey> = expanded.rows.iter().map(|r| r.key.clone()).collect();
    assert_eq!(
        next_selected_for_live_session(None, &folder_keys, eid),
        Some(RowKey {
            section: Section::Folders,
            id: RowId::Live(eid),
        })
    );

    let collapsed = project_tree(&[folder("f1", "Work", true)], &nodes, &now_closed, now);
    let hidden_keys: Vec<RowKey> = collapsed.rows.iter().map(|r| r.key.clone()).collect();
    assert_eq!(
        next_selected_for_live_session(None, &hidden_keys, eid),
        None
    );
}
