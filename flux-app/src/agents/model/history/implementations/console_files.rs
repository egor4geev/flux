use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::{fs, io};

use serde_json::{Value, json};

use crate::agents::model::history::{ConsoleState, console_path, key, read_with_legacy};

/// How many sessions "Now" and the archive keep at most.
const MAX_CONSOLE: usize = 200;

pub fn load_console(root: &Path) -> ConsoleState {
    console_path()
        .map(|file| read_with_legacy(&file, "claude-console.json", read_console))
        .and_then(|mut projects| projects.remove(&key(root)))
        .unwrap_or_default()
}

/// Remembers the project's console (an empty one — the project is forgotten).
pub fn save_console(root: &Path, state: &ConsoleState) {
    let Some(file) = console_path() else {
        return;
    };
    let mut projects = read_with_legacy(&file, "claude-console.json", read_console);
    if state.now.is_empty() && state.archived.is_empty() {
        projects.remove(&key(root));
    } else {
        projects.insert(key(root), state.clone());
    }
    if let Err(error) = write(&file, &serialize_console(&projects)) {
        eprintln!("flux: {}: {error}", file.display());
    }
}

fn read_console(file: &Path) -> BTreeMap<String, ConsoleState> {
    match fs::read_to_string(file) {
        Ok(text) => parse_console(&text),
        Err(error) if error.kind() == io::ErrorKind::NotFound => BTreeMap::new(),
        Err(error) => {
            eprintln!("flux: {}: {error}", file.display());
            BTreeMap::new()
        }
    }
}

/// `{"projects": {"/root": {"now": ["…"], "archived": ["…"], "agents": {"id": "gemini"}}}}`;
/// anything else is skipped.
fn parse_console(text: &str) -> BTreeMap<String, ConsoleState> {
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

fn serialize_console(projects: &BTreeMap<String, ConsoleState>) -> String {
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

/// Through a temporary file next to the target and a `rename`: never half-written; the process id
/// in its name keeps two Flux windows apart.
pub(in crate::agents::model::history) fn write(file: &Path, text: &str) -> io::Result<()> {
    if let Some(dir) = file.parent() {
        fs::create_dir_all(dir)?;
    }
    let mut temp = file.as_os_str().to_owned();
    temp.push(format!(".{}.tmp", std::process::id()));
    let temp = PathBuf::from(temp);
    fs::write(&temp, text)?;
    fs::rename(&temp, file).inspect_err(|_| {
        fs::remove_file(&temp).ok();
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agents::model::history::file_path_for;

    #[test]
    fn the_console_round_trips_and_archived_ids_leave_now() {
        // Its own folder: the other file test removes its own when done.
        let dir = std::env::temp_dir().join(format!("flux-claude-console-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let file = dir.join("agent-console.json");
        let state = ConsoleState {
            now: vec!["a".into(), "b".into()],
            archived: vec!["c".into()],
            agents: BTreeMap::from([("b".into(), "gemini".into())]),
        };
        let projects = BTreeMap::from([("/Users/me/app".to_string(), state)]);
        write(&file, &serialize_console(&projects)).unwrap();
        assert_eq!(read_console(&file), projects);
        let text = r#"{"projects": {"/a": {"now": ["x", "", "y", "x", 5], "archived": ["y"], "agents": {"x": "gemini", "gone": "claude"}},
            "/b": {"now": []}}}"#;
        assert_eq!(
            parse_console(text),
            BTreeMap::from([(
                "/a".to_string(),
                ConsoleState {
                    now: vec!["x".into()],
                    archived: vec!["y".into()],
                    agents: BTreeMap::from([("x".into(), "gemini".into())]),
                }
            )])
        );
        assert_eq!(
            file_path_for("agent-console.json", None, false, Some("/Users/me".into())),
            Some(crate::base::settings::support_file(
                "/Users/me",
                "agent-console.json"
            ))
        );
        fs::remove_dir_all(dir).ok();
    }
}
