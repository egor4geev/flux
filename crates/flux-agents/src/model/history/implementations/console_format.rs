use std::collections::{BTreeMap, HashSet};

use serde_json::{Value, json};

use crate::model::history::{ChatFolder, ConsoleState};

/// How many sessions "Now" and the archive keep at most.
const MAX_CONSOLE: usize = 200;

/// How many user-created folders a project keeps at most.
const MAX_FOLDERS: usize = 200;

/// `{"projects": {"/root": {"now": ["…"], "archived": ["…"], "agents": {"id": "gemini"}, "folders": [...], "session_folders": {...}, "session_parents": {...}}}}`;
/// anything else is skipped.
pub(crate) fn parse_console(text: &str) -> BTreeMap<String, ConsoleState> {
    let Ok(value) = serde_json::from_str::<Value>(text) else {
        return BTreeMap::new();
    };
    let Some(projects) = value["projects"].as_object() else {
        return BTreeMap::new();
    };
    projects
        .iter()
        .map(|(root, project)| (root.clone(), parse_project(project)))
        .filter(|(_, state)| !state.is_empty())
        .collect()
}

fn parse_project(project: &Value) -> ConsoleState {
    let archived = parse_ids(&project["archived"]);
    let now: Vec<String> = parse_ids(&project["now"])
        .into_iter()
        .filter(|id| !archived.contains(id))
        .collect();
    let agents = parse_agents(&project["agents"], &now, &archived);
    let folders = parse_folders(&project["folders"]);
    let session_folders = parse_session_folders(&project["session_folders"], &folders);
    let session_parents = parse_session_parents(&project["session_parents"]);
    let subagents = session_parents
        .keys()
        .filter_map(|id| {
            let policy = serde_json::from_value(project["subagents"][id].clone()).ok()?;
            Some((id.clone(), policy))
        })
        .collect();
    let receipts = session_parents
        .keys()
        .filter_map(|id| {
            let read = serde_json::from_value(project["receipts"][id].clone()).ok()?;
            Some((id.clone(), read))
        })
        .collect();
    ConsoleState {
        receipts,
        subagents,
        now,
        archived,
        agents,
        folders,
        session_folders,
        session_parents,
    }
}

fn parse_ids(value: &Value) -> Vec<String> {
    let mut ids: Vec<String> = Vec::new();
    for id in value.as_array().into_iter().flatten() {
        if let Some(id) = id.as_str().filter(|id| !id.is_empty())
            && !ids.iter().any(|known| known == id)
        {
            ids.push(id.to_string());
        }
    }
    ids.truncate(MAX_CONSOLE);
    ids
}

fn parse_agents(value: &Value, now: &[String], archived: &[String]) -> BTreeMap<String, String> {
    value
        .as_object()
        .map(|map| {
            map.iter()
                .filter_map(|(id, agent)| {
                    let agent = agent.as_str().filter(|s| !s.is_empty())?;
                    if now.contains(id) || archived.contains(id) {
                        Some((id.clone(), agent.to_string()))
                    } else {
                        None
                    }
                })
                .collect()
        })
        .unwrap_or_default()
}

fn parse_folders(value: &Value) -> Vec<ChatFolder> {
    let mut folders = Vec::new();
    let mut seen = HashSet::new();
    for entry in value.as_array().into_iter().flatten() {
        let Some(obj) = entry.as_object() else {
            continue;
        };
        let Some(id) = obj
            .get("id")
            .and_then(Value::as_str)
            .filter(|id| !id.trim().is_empty())
        else {
            continue;
        };
        let Some(name) = obj
            .get("name")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|name| !name.is_empty())
        else {
            continue;
        };
        if !seen.insert(id.to_string()) {
            continue;
        }
        let collapsed = obj
            .get("collapsed")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        folders.push(ChatFolder {
            id: id.to_string(),
            name: name.to_string(),
            collapsed,
        });
        if folders.len() >= MAX_FOLDERS {
            break;
        }
    }
    folders
}

fn parse_session_folders(value: &Value, folders: &[ChatFolder]) -> BTreeMap<String, String> {
    let valid: HashSet<&str> = folders.iter().map(|folder| folder.id.as_str()).collect();
    if valid.is_empty() {
        return BTreeMap::new();
    }
    value
        .as_object()
        .map(|map| {
            map.iter()
                .filter_map(|(session_id, folder_id)| {
                    if session_id.trim().is_empty() {
                        return None;
                    }
                    let folder_id = folder_id.as_str()?;
                    valid
                        .contains(folder_id)
                        .then(|| (session_id.clone(), folder_id.to_string()))
                })
                .collect()
        })
        .unwrap_or_default()
}

fn parse_session_parents(value: &Value) -> BTreeMap<String, String> {
    value
        .as_object()
        .map(|map| {
            map.iter()
                .filter_map(|(child_id, parent_id)| {
                    if child_id.trim().is_empty() {
                        return None;
                    }
                    let parent_id = parent_id.as_str().filter(|id| !id.trim().is_empty())?;
                    (child_id != parent_id).then(|| (child_id.clone(), parent_id.to_string()))
                })
                .collect()
        })
        .unwrap_or_default()
}

pub(crate) fn serialize_console(projects: &BTreeMap<String, ConsoleState>) -> String {
    let projects: serde_json::Map<String, Value> = projects
        .iter()
        .map(|(root, state)| {
            let now: Vec<&String> = state.now.iter().take(MAX_CONSOLE).collect();
            let archived: Vec<&String> = state.archived.iter().take(MAX_CONSOLE).collect();
            let mut obj = json!({ "now": now, "archived": archived });
            if let Some(map) = obj.as_object_mut() {
                if !state.receipts.is_empty() {
                    map.insert("receipts".into(), json!(state.receipts));
                }
                if !state.agents.is_empty() {
                    map.insert("agents".into(), json!(state.agents));
                }
                if !state.folders.is_empty() {
                    let folders: Vec<Value> = state
                        .folders
                        .iter()
                        .take(MAX_FOLDERS)
                        .map(|folder| {
                            json!({
                                "id": folder.id,
                                "name": folder.name,
                                "collapsed": folder.collapsed,
                            })
                        })
                        .collect();
                    map.insert("folders".into(), Value::Array(folders));
                }
                if !state.session_folders.is_empty() {
                    map.insert("session_folders".into(), json!(state.session_folders));
                }
                if !state.subagents.is_empty() {
                    map.insert("subagents".into(), json!(state.subagents));
                }
                if !state.session_parents.is_empty() {
                    map.insert("session_parents".into(), json!(state.session_parents));
                }
            }
            (root.clone(), obj)
        })
        .collect();
    serde_json::to_string_pretty(&json!({ "projects": projects })).unwrap_or_default() + "\n"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_legacy_console_without_folders_or_parents() {
        let legacy = r#"{
            "projects": {
                "/repo": {
                    "now": ["s1", "s2"],
                    "archived": ["s3"],
                    "agents": {"s2": "codex"}
                }
            }
        }"#;
        let parsed = parse_console(legacy);
        assert_eq!(
            parsed,
            BTreeMap::from([(
                "/repo".to_string(),
                ConsoleState {
                    now: vec!["s1".into(), "s2".into()],
                    archived: vec!["s3".into()],
                    agents: BTreeMap::from([("s2".into(), "codex".into())]),
                    folders: Vec::new(),
                    session_folders: BTreeMap::new(),
                    session_parents: BTreeMap::new(),
                    receipts: BTreeMap::new(),
                    subagents: BTreeMap::new(),
                },
            )])
        );
    }

    #[test]
    fn omits_empty_new_fields_when_serializing() {
        let projects = BTreeMap::from([(
            "/repo".to_string(),
            ConsoleState {
                now: vec!["s1".into()],
                archived: Vec::new(),
                ..ConsoleState::default()
            },
        )]);
        let text = serialize_console(&projects);
        let value: Value = serde_json::from_str(&text).unwrap();
        let repo = value["projects"]["/repo"].as_object().unwrap();
        assert!(repo.contains_key("now"));
        assert!(repo.contains_key("archived"));
        assert!(!repo.contains_key("agents"));
        assert!(!repo.contains_key("folders"));
        assert!(!repo.contains_key("session_folders"));
        assert!(!repo.contains_key("subagents"));
        assert!(!repo.contains_key("session_parents"));
    }

    #[test]
    fn round_trips_folders_history_bindings_and_parents_even_when_now_and_archived_empty() {
        let state = ConsoleState {
            now: Vec::new(),
            archived: Vec::new(),
            agents: BTreeMap::new(),
            folders: vec![
                ChatFolder {
                    id: "f1".into(),
                    name: "Work".into(),
                    collapsed: false,
                },
                ChatFolder {
                    id: "f2".into(),
                    name: "Research".into(),
                    collapsed: true,
                },
            ],
            session_folders: BTreeMap::from([
                ("closed-history-1".into(), "f1".into()),
                ("closed-subagent-1".into(), "f1".into()),
            ]),
            receipts: BTreeMap::from([(
                "closed-subagent-1".into(),
                BTreeMap::from([(2, (45, 123))]),
            )]),
            subagents: BTreeMap::from([(
                "closed-subagent-1".into(),
                crate::model::history::SavedSubagent {
                    read_only: false,
                    mode: "default".into(),
                    worktree: Some("flux-agent-1-2".into()),
                    closed: false,
                },
            )]),
            session_parents: BTreeMap::from([(
                "closed-subagent-1".into(),
                "closed-history-1".into(),
            )]),
        };
        assert!(!state.is_empty());
        let projects = BTreeMap::from([("/repo".to_string(), state)]);
        let serialized = serialize_console(&projects);
        assert_eq!(parse_console(&serialized), projects);
    }

    #[test]
    fn drops_invalid_folders_dangling_mappings_and_self_parent_cycles() {
        let text = r#"{
            "projects": {
                "/repo": {
                    "now": ["live-1"],
                    "archived": [],
                    "folders": [
                        {"id": "f1", "name": "  Alpha  "},
                        {"id": "f1", "name": "Duplicate ID"},
                        {"id": "   ", "name": "Whitespace ID"},
                        {"id": "f2", "name": "   "},
                        {"id": "f3", "name": "Beta", "collapsed": true},
                        {"id": "f4", "name": 42},
                        "not-an-object"
                    ],
                    "session_folders": {
                        "live-1": "f1",
                        "history-only": "f3",
                        "dangling": "missing-folder",
                        "": "f1",
                        "bad-type": 123
                    },
                    "session_parents": {
                        "child-1": "history-only",
                        "self-cycle": "self-cycle",
                        "": "live-1",
                        "blank-parent": "   ",
                        "bad-type": true
                    }
                },
                "/empty": {
                    "now": [],
                    "archived": [],
                    "folders": [{"id": "", "name": "Invalid"}],
                    "session_folders": {"s1": "missing"},
                    "session_parents": {"x": "x"}
                }
            }
        }"#;
        let parsed = parse_console(text);
        assert_eq!(parsed.len(), 1);
        let state = &parsed["/repo"];
        assert_eq!(
            state.folders,
            vec![
                ChatFolder {
                    id: "f1".into(),
                    name: "Alpha".into(),
                    collapsed: false,
                },
                ChatFolder {
                    id: "f3".into(),
                    name: "Beta".into(),
                    collapsed: true,
                },
            ]
        );
        assert_eq!(
            state.session_folders,
            BTreeMap::from([
                ("history-only".into(), "f3".into()),
                ("live-1".into(), "f1".into()),
            ])
        );
        assert_eq!(
            state.session_parents,
            BTreeMap::from([("child-1".into(), "history-only".into())])
        );
    }

    #[test]
    fn caps_folders_at_max_folders() {
        let raw_folders: Vec<Value> = (0..(MAX_FOLDERS + 25))
            .map(|i| json!({"id": format!("f-{i}"), "name": format!("Folder {i}")}))
            .collect();
        let text = json!({
            "projects": {
                "/repo": {
                    "now": [],
                    "archived": [],
                    "folders": raw_folders
                }
            }
        })
        .to_string();
        let parsed = parse_console(&text);
        assert_eq!(parsed["/repo"].folders.len(), MAX_FOLDERS);
    }

    #[test]
    fn skips_orphaned_or_corrupt_subagents_and_accepts_legacy_parents_without_subagents() {
        let text = r#"{
            "projects": {
                "/repo": {
                    "now": ["p1", "c1", "c2"],
                    "archived": [],
                    "session_parents": {
                        "c1": "p1",
                        "c2": "p1"
                    },
                    "subagents": {
                        "c1": {"mode": "plan", "read_only": true, "worktree": null, "closed": false},
                        "c2": {"broken": 123},
                        "orphan": {"mode": "default", "read_only": false, "worktree": null, "closed": false}
                    }
                }
            }
        }"#;
        let parsed = parse_console(text);
        let state = &parsed["/repo"];
        assert_eq!(state.subagents.len(), 1);
        assert_eq!(
            state.subagents.get("c1"),
            Some(&crate::model::history::SavedSubagent {
                mode: "plan".into(),
                read_only: true,
                worktree: None,
                closed: false,
            })
        );
        assert!(!state.subagents.contains_key("c2"));
        assert!(!state.subagents.contains_key("orphan"));
    }
}
