use std::collections::BTreeMap;
use std::path::Path;

use serde_json::{Value, json};

use crate::agents::api::OpenSessions;
use crate::agents::model::history::SessionPlace;

/// How many sessions of one project come back after a restart at most.
const MAX_OPEN: usize = 20;

pub(in crate::agents) fn key(root: &Path) -> String {
    root.to_string_lossy().into_owned()
}

/// `{"projects": {"/root": {"sessions": [{"id": "…", "place": "panel", "agent": "gemini"}], "active": "…"}}}`;
/// anything else in the file is skipped.
pub(in crate::agents) fn parse(text: &str) -> BTreeMap<String, OpenSessions> {
    let Ok(value) = serde_json::from_str::<Value>(text) else {
        return BTreeMap::new();
    };
    let Some(projects) = value["projects"].as_object() else {
        return BTreeMap::new();
    };
    projects
        .iter()
        .map(|(root, project)| {
            let mut sessions: Vec<(String, SessionPlace)> = Vec::new();
            let mut agents: BTreeMap<String, String> = BTreeMap::new();
            for session in project["sessions"].as_array().into_iter().flatten() {
                let (Some(id), Some(place)) = (
                    session["id"].as_str().filter(|id| !id.is_empty()),
                    session["place"].as_str().and_then(SessionPlace::from_key),
                ) else {
                    continue;
                };
                if !sessions.iter().any(|(known, _)| known == id) {
                    sessions.push((id.to_string(), place));
                    if let Some(agent) = session["agent"].as_str().filter(|s| !s.is_empty()) {
                        agents.insert(id.to_string(), agent.to_string());
                    }
                }
            }
            sessions.truncate(MAX_OPEN);
            agents.retain(|id, _| sessions.iter().any(|(known, _)| known == id));
            let active = project["active"]
                .as_str()
                .filter(|active| sessions.iter().any(|(id, _)| id == active))
                .map(str::to_string);
            (
                root.clone(),
                OpenSessions {
                    sessions,
                    active,
                    agents,
                },
            )
        })
        .filter(|(_, open)| !open.sessions.is_empty())
        .collect()
}

pub(in crate::agents) fn serialize(projects: &BTreeMap<String, OpenSessions>) -> String {
    let projects: serde_json::Map<String, Value> = projects
        .iter()
        .map(|(root, open)| {
            let sessions: Vec<Value> = open
                .sessions
                .iter()
                .take(MAX_OPEN)
                .map(|(id, place)| {
                    if let Some(agent) = open.agents.get(id) {
                        json!({ "id": id, "place": place.key(), "agent": agent })
                    } else {
                        json!({ "id": id, "place": place.key() })
                    }
                })
                .collect();
            (
                root.clone(),
                json!({ "sessions": sessions, "active": open.active }),
            )
        })
        .collect();
    serde_json::to_string_pretty(&json!({ "projects": projects })).unwrap_or_default() + "\n"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn broken_entries_are_skipped() {
        let text = r#"{"projects": {
            "/a": {"sessions": [{"id": "x", "place": "panel"}, {"id": "", "place": "panel"},
                                {"id": "y", "place": "nowhere"}, {"id": "x", "place": "editor"}],
                   "active": "gone"},
            "/b": "not an object"
        }}"#;
        let projects = parse(text);
        assert_eq!(
            projects.get("/a"),
            Some(&OpenSessions {
                // The Claude window's pill comes back as a tab.
                sessions: vec![("x".into(), SessionPlace::Editor)],
                active: None,
                agents: BTreeMap::new(),
            })
        );
        assert_eq!(projects.len(), 1);
        assert!(parse("not json").is_empty());
    }
}
