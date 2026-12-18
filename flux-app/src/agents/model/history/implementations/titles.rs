use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Mutex;
use std::{fs, io};

use flux_agent::SavedSession;
use serde_json::{Value, json};

use crate::agents::model::history::{titles_path, write};

// --- Flux-managed custom session titles (for agents without native `rename_session`) ---

/// Serializes read-modify-write updates to `agent-titles.json` across threads of this process.
static TITLES_LOCK: Mutex<()> = Mutex::new(());

/// Per-agent map of `session_id -> custom title`.
type TitlesByAgent = BTreeMap<String, BTreeMap<String, String>>;

/// Returns the saved Flux-side custom title for `(agent_id, session_id)`, if any.
pub fn load_session_title(agent_id: &str, session_id: &str) -> Option<String> {
    let file = titles_path()?;
    load_session_title_from(&file, agent_id, session_id)
}

/// Persists a Flux-side custom title for `(agent_id, session_id)` in `agent-titles.json`.
pub fn save_session_title(agent_id: &str, session_id: &str, title: &str) {
    let Some(file) = titles_path() else {
        return;
    };
    save_session_title_in(&file, agent_id, session_id, title);
}

/// Removes a saved custom title when a session is deleted.
pub fn forget_session_title(agent_id: &str, session_id: &str) {
    let Some(file) = titles_path() else {
        return;
    };
    forget_session_title_in(&file, agent_id, session_id);
}

/// Applies saved Flux-side custom titles onto listed [`SavedSession`]s.
pub fn apply_custom_titles(sessions: &mut [SavedSession]) {
    if sessions.is_empty() {
        return;
    }
    let Some(file) = titles_path() else {
        return;
    };
    apply_custom_titles_from(&file, sessions);
}

fn load_session_title_from(file: &Path, agent_id: &str, session_id: &str) -> Option<String> {
    if agent_id.is_empty() || session_id.is_empty() {
        return None;
    }
    let _guard = TITLES_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    read_titles(file)
        .get(agent_id)
        .and_then(|sessions| sessions.get(session_id))
        .cloned()
}

fn save_session_title_in(file: &Path, agent_id: &str, session_id: &str, title: &str) {
    let title = title.trim();
    if agent_id.is_empty() || session_id.is_empty() || title.is_empty() {
        return;
    }
    let _guard = TITLES_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut titles = read_titles(file);
    let agent = titles.entry(agent_id.to_string()).or_default();
    if agent.get(session_id).map(String::as_str) == Some(title) {
        return;
    }
    agent.insert(session_id.to_string(), title.to_string());
    if let Err(error) = write(file, &serialize_titles(&titles)) {
        eprintln!("flux: {}: {error}", file.display());
    }
}

fn forget_session_title_in(file: &Path, agent_id: &str, session_id: &str) {
    if agent_id.is_empty() || session_id.is_empty() {
        return;
    }
    let _guard = TITLES_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut titles = read_titles(file);
    let removed = titles
        .get_mut(agent_id)
        .and_then(|sessions| sessions.remove(session_id))
        .is_some();
    if !removed {
        return;
    }
    titles.retain(|_, sessions| !sessions.is_empty());
    if let Err(error) = write(file, &serialize_titles(&titles)) {
        eprintln!("flux: {}: {error}", file.display());
    }
}

fn apply_custom_titles_from(file: &Path, sessions: &mut [SavedSession]) {
    let titles = {
        let _guard = TITLES_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        read_titles(file)
    };
    if titles.is_empty() {
        return;
    }
    for saved in sessions {
        if let Some(title) = titles
            .get(saved.agent_id.as_str())
            .and_then(|by_id| by_id.get(&saved.id))
        {
            saved.title = title.clone();
        }
    }
}

fn read_titles(file: &Path) -> TitlesByAgent {
    match fs::read_to_string(file) {
        Ok(text) => parse_titles(&text),
        Err(error) if error.kind() == io::ErrorKind::NotFound => TitlesByAgent::new(),
        Err(error) => {
            eprintln!("flux: {}: {error}", file.display());
            TitlesByAgent::new()
        }
    }
}

/// `{"agents": {"gemini": {"<session-id>": "Custom title"}}}`; anything else is skipped.
fn parse_titles(text: &str) -> TitlesByAgent {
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

fn serialize_titles(titles: &TitlesByAgent) -> String {
    serde_json::to_string_pretty(&json!({ "agents": titles })).unwrap_or_default() + "\n"
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::UNIX_EPOCH;

    #[test]
    fn custom_session_titles_round_trip_isolate_agents_and_clean_up() {
        let dir = std::env::temp_dir().join(format!("flux-agent-titles-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let file = dir.join("agent-titles.json");

        assert_eq!(load_session_title_from(&file, "gemini", "s1"), None);

        save_session_title_in(&file, "gemini", "s1", "  Автоматизация 0.8.0  ");
        save_session_title_in(&file, "gemini", "s2", "Second chat");
        // Empty titles and empty ids are ignored.
        save_session_title_in(&file, "gemini", "s3", "   ");
        save_session_title_in(&file, "gemini", "", "Nope");

        assert_eq!(
            load_session_title_from(&file, "gemini", "s1").as_deref(),
            Some("Автоматизация 0.8.0")
        );
        // Different agent with same session id stays isolated.
        assert_eq!(load_session_title_from(&file, "claude", "s1"), None);

        // Overwrite existing title.
        save_session_title_in(&file, "gemini", "s1", "Flux 0.8.0 — Part 2");
        assert_eq!(
            load_session_title_from(&file, "gemini", "s1").as_deref(),
            Some("Flux 0.8.0 — Part 2")
        );

        // Applying custom titles updates matching SavedSessions only.
        let mut sessions = vec![
            SavedSession {
                id: "s1".into(),
                agent_id: flux_agent::AgentId::from("gemini"),
                title: "Auto Title From Agy".into(),
                prompt: None,
                branch: None,
                modified: UNIX_EPOCH,
                size: None,
                path: None,
            },
            SavedSession {
                id: "s1".into(),
                agent_id: flux_agent::AgentId::from("claude"),
                title: "Claude Native Title".into(),
                prompt: None,
                branch: None,
                modified: UNIX_EPOCH,
                size: None,
                path: None,
            },
        ];
        apply_custom_titles_from(&file, &mut sessions);
        assert_eq!(sessions[0].title, "Flux 0.8.0 — Part 2");
        assert_eq!(sessions[1].title, "Claude Native Title");

        // Deleting a session forgets its custom title without affecting siblings.
        forget_session_title_in(&file, "gemini", "s1");
        assert_eq!(load_session_title_from(&file, "gemini", "s1"), None);
        assert_eq!(
            load_session_title_from(&file, "gemini", "s2").as_deref(),
            Some("Second chat")
        );

        // Broken JSON is tolerated cleanly.
        assert!(parse_titles("not json").is_empty());
        assert_eq!(
            parse_titles(
                r#"{"agents": {"gemini": {"ok": "  Good  ", "": "bad", "empty": "   ", "num": 42}, "": {"x": "y"}, "bad": 123}}"#
            ),
            BTreeMap::from([(
                "gemini".to_string(),
                BTreeMap::from([("ok".to_string(), "Good".to_string())])
            )])
        );

        fs::remove_dir_all(dir).ok();
    }
}
