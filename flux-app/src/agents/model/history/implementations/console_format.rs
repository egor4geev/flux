use std::collections::BTreeMap;

use serde_json::{Value, json};

use crate::agents::model::history::ConsoleState;

/// How many sessions "Now" and the archive keep at most.
const MAX_CONSOLE: usize = 200;

/// `{"projects": {"/root": {"now": ["…"], "archived": ["…"], "agents": {"id": "gemini"}}}}`;
/// anything else is skipped.
pub(in crate::agents) fn parse_console(text: &str) -> BTreeMap<String, ConsoleState> {
    let Ok(value) = serde_json::from_str::<Value>(text) else {
        return BTreeMap::new();
    };
    let Some(projects) = value["projects"].as_object() else {
        return BTreeMap::new();
    };
    let ids = |value: &Value| {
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
    };
    projects
        .iter()
        .map(|(root, project)| {
            let archived = ids(&project["archived"]);
            let now = ids(&project["now"])
                .into_iter()
                .filter(|id| !archived.contains(id))
                .collect::<Vec<_>>();
            let agents = project["agents"]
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
                .unwrap_or_default();
            (
                root.clone(),
                ConsoleState {
                    now,
                    archived,
                    agents,
                },
            )
        })
        .filter(|(_, state)| !state.now.is_empty() || !state.archived.is_empty())
        .collect()
}

pub(in crate::agents) fn serialize_console(projects: &BTreeMap<String, ConsoleState>) -> String {
    let projects: serde_json::Map<String, Value> = projects
        .iter()
        .map(|(root, state)| {
            let now: Vec<&String> = state.now.iter().take(MAX_CONSOLE).collect();
            let archived: Vec<&String> = state.archived.iter().take(MAX_CONSOLE).collect();
            let mut obj = json!({ "now": now, "archived": archived });
            if !state.agents.is_empty()
                && let Some(map) = obj.as_object_mut()
            {
                map.insert("agents".into(), json!(state.agents));
            }
            (root.clone(), obj)
        })
        .collect();
    serde_json::to_string_pretty(&json!({ "projects": projects })).unwrap_or_default() + "\n"
}
