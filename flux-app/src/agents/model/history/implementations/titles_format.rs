use std::collections::BTreeMap;

use serde_json::{Value, json};

/// Per-agent map of `session_id -> custom title`.
pub(in crate::agents) type TitlesByAgent = BTreeMap<String, BTreeMap<String, String>>;

/// `{"agents": {"gemini": {"<session-id>": "Custom title"}}}`; anything else is skipped.
pub(in crate::agents) fn parse_titles(text: &str) -> TitlesByAgent {
    let Ok(value) = serde_json::from_str::<Value>(text) else {
        return TitlesByAgent::new();
    };
    let Some(agents) = value["agents"].as_object() else {
        return TitlesByAgent::new();
    };
    agents
        .iter()
        .filter(|(agent_id, _)| !agent_id.is_empty())
        .filter_map(|(agent_id, entries)| {
            let map = entries.as_object()?;
            let cleaned: BTreeMap<String, String> = map
                .iter()
                .filter_map(|(id, title)| {
                    if id.is_empty() {
                        return None;
                    }
                    let title = title.as_str()?.trim();
                    (!title.is_empty()).then(|| (id.clone(), title.to_string()))
                })
                .collect();
            (!cleaned.is_empty()).then(|| (agent_id.clone(), cleaned))
        })
        .collect()
}

pub(in crate::agents) fn serialize_titles(titles: &TitlesByAgent) -> String {
    serde_json::to_string_pretty(&json!({ "agents": titles })).unwrap_or_default() + "\n"
}
