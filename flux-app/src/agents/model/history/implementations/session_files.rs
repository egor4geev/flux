use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::{fs, io};

use serde_json::{Value, json};

use crate::agents::api::OpenSessions;
use crate::agents::model::history::{SessionPlace, write};

/// How many sessions of one project come back after a restart at most.
const MAX_OPEN: usize = 20;

/// The sessions open when the project last closed.
pub fn load_open(root: &Path) -> OpenSessions {
    store_path()
        .map(|file| read_with_legacy(&file, "claude-sessions.json", read))
        .and_then(|mut projects| projects.remove(&key(root)))
        .unwrap_or_default()
}

/// Remembers the project's open sessions (none — the project is forgotten). Errors go to stderr:
/// the window works on without them.
pub fn save_open(root: &Path, open: &OpenSessions) {
    let Some(file) = store_path() else {
        return;
    };
    let mut projects = read_with_legacy(&file, "claude-sessions.json", read);
    if open.sessions.is_empty() {
        projects.remove(&key(root));
    } else {
        projects.insert(key(root), open.clone());
    }
    if let Err(error) = write(&file, &serialize(&projects)) {
        eprintln!("flux: {}: {error}", file.display());
    }
}

pub(in crate::agents::model::history) fn key(root: &Path) -> String {
    root.to_string_lossy().into_owned()
}

fn store_path() -> Option<PathBuf> {
    store_path_for(
        std::env::var_os("FLUX_AGENT_SESSIONS_FILE")
            .or_else(|| std::env::var_os("FLUX_CLAUDE_SESSIONS_FILE")),
        std::env::var_os("FLUX_SCENARIO").is_some(),
        flux_platform::paths::home().map(std::ffi::OsString::from),
    )
}

/// Where the looks of the plugins' answered steps are kept (`crate::plugins::tools`): next to the
/// open sessions' file.
pub(crate) fn plugin_steps_path() -> Option<PathBuf> {
    // Tests never touch the user's files.
    if cfg!(test) {
        return None;
    }
    store_path().map(|file| file.with_file_name("agent-plugin-steps.json"))
}

/// Legacy path for plugin steps (`claude-plugin-steps.json`), read once if the new file is absent.
pub(crate) fn legacy_plugin_steps_path() -> Option<PathBuf> {
    if cfg!(test) {
        return None;
    }
    store_path().map(|file| file.with_file_name("claude-plugin-steps.json"))
}

pub(in crate::agents::model::history) fn console_path() -> Option<PathBuf> {
    file_path_for(
        "agent-console.json",
        std::env::var_os("FLUX_AGENT_CONSOLE_FILE")
            .or_else(|| std::env::var_os("FLUX_CLAUDE_CONSOLE_FILE")),
        std::env::var_os("FLUX_SCENARIO").is_some(),
        flux_platform::paths::home().map(std::ffi::OsString::from),
    )
}

pub(in crate::agents::model::history) fn titles_path() -> Option<PathBuf> {
    let explicit = std::env::var_os("FLUX_AGENT_TITLES_FILE");
    let sessions_file = std::env::var_os("FLUX_AGENT_SESSIONS_FILE")
        .or_else(|| std::env::var_os("FLUX_CLAUDE_SESSIONS_FILE"));
    titles_path_for(
        explicit,
        sessions_file,
        cfg!(test),
        std::env::var_os("FLUX_SCENARIO").is_some(),
        flux_platform::paths::home().map(std::ffi::OsString::from),
    )
}

/// Resolves `agent-titles.json`: explicit `FLUX_AGENT_TITLES_FILE` wins; otherwise a sibling next
/// to an explicitly redirected `FLUX_AGENT_SESSIONS_FILE` / `FLUX_CLAUDE_SESSIONS_FILE` (so
/// isolated profiles like `Flux Check.app` and `scripts/first-run.sh` never share titles with the
/// main Flux); otherwise Application Support outside unit tests and scenarios.
fn titles_path_for(
    explicit: Option<OsString>,
    sessions_file: Option<OsString>,
    in_test: bool,
    scenario: bool,
    home: Option<OsString>,
) -> Option<PathBuf> {
    if let Some(file) = explicit.filter(|f| !f.is_empty()) {
        return Some(file.into());
    }
    if let Some(sessions) = sessions_file.filter(|f| !f.is_empty()) {
        return Some(PathBuf::from(sessions).with_file_name("agent-titles.json"));
    }
    if in_test || scenario {
        return None;
    }
    let home = PathBuf::from(home?);
    Some(flux_platform::paths::support_dir_in(&home).join("agent-titles.json"))
}

/// Where the open sessions are kept: an explicit file, otherwise (outside a scenario) Application
/// Support.
fn store_path_for(
    file: Option<OsString>,
    scenario: bool,
    home: Option<OsString>,
) -> Option<PathBuf> {
    file_path_for("agent-sessions.json", file, scenario, home)
}

/// Reads `file`, falling back once to a sibling `legacy_name` when `file` does not exist yet.
pub(in crate::agents::model::history) fn read_with_legacy<T>(
    file: &Path,
    legacy_name: &str,
    reader: impl Fn(&Path) -> T,
) -> T {
    if file.exists() {
        return reader(file);
    }
    let legacy = file.with_file_name(legacy_name);
    if legacy != file && legacy.exists() {
        return reader(&legacy);
    }
    reader(file)
}

/// A file of Flux's own in Application Support (`name`), unless an explicit one is given; in
/// scenarios without one — none.
pub(in crate::agents::model::history) fn file_path_for(
    name: &str,
    file: Option<OsString>,
    scenario: bool,
    home: Option<OsString>,
) -> Option<PathBuf> {
    if let Some(file) = file.filter(|file| !file.is_empty()) {
        return Some(file.into());
    }
    if scenario {
        return None;
    }
    let home = PathBuf::from(home?);
    Some(flux_platform::paths::support_dir_in(&home).join(name))
}

fn read(file: &Path) -> BTreeMap<String, OpenSessions> {
    match fs::read_to_string(file) {
        Ok(text) => parse(&text),
        Err(error) if error.kind() == io::ErrorKind::NotFound => BTreeMap::new(),
        Err(error) => {
            eprintln!("flux: {}: {error}", file.display());
            BTreeMap::new()
        }
    }
}

/// `{"projects": {"/root": {"sessions": [{"id": "…", "place": "panel", "agent": "gemini"}], "active": "…"}}}`;
/// anything else in the file is skipped.
fn parse(text: &str) -> BTreeMap<String, OpenSessions> {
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

fn serialize(projects: &BTreeMap<String, OpenSessions>) -> String {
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
    use crate::agents::model::history::now_seconds;

    #[test]
    fn the_open_sessions_round_trip_through_the_file() {
        let dir = tempfile_dir();
        let file = dir.join("agent-sessions.json");
        let mut projects = BTreeMap::new();
        let open = OpenSessions {
            sessions: vec![
                ("a".into(), SessionPlace::Editor),
                ("b".into(), SessionPlace::Editor),
                ("c".into(), SessionPlace::Editor),
            ],
            active: Some("c".into()),
            agents: BTreeMap::from([("b".into(), "gemini".into())]),
        };
        projects.insert("/Users/me/app".to_string(), open.clone());
        write(&file, &serialize(&projects)).unwrap();
        assert_eq!(read(&file), projects);
        // Legacy fallback: when agent-sessions.json is missing, claude-sessions.json is read once.
        let legacy_dir = dir.join("legacy");
        fs::create_dir_all(&legacy_dir).unwrap();
        let legacy_file = legacy_dir.join("claude-sessions.json");
        write(&legacy_file, &serialize(&projects)).unwrap();
        assert_eq!(
            read_with_legacy(
                &legacy_dir.join("agent-sessions.json"),
                "claude-sessions.json",
                read
            ),
            projects
        );
        // An empty project isn't kept; a missing file reads as nothing.
        assert!(
            parse(&serialize(&BTreeMap::from([(
                "/x".to_string(),
                OpenSessions::default()
            )])))
            .is_empty()
        );
        assert!(read(&dir.join("missing.json")).is_empty());
        fs::remove_dir_all(dir).ok();
    }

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

    #[test]
    fn the_file_is_explicit_or_in_application_support_outside_scenarios() {
        let home = Some(OsString::from("/Users/me"));
        assert_eq!(
            store_path_for(Some("/tmp/s.json".into()), true, home.clone()),
            Some(PathBuf::from("/tmp/s.json"))
        );
        assert_eq!(store_path_for(None, true, home.clone()), None);
        assert_eq!(
            store_path_for(None, false, home.clone()),
            Some(crate::base::settings::support_file(
                "/Users/me",
                "agent-sessions.json"
            ))
        );
        // Custom titles follow explicit override, else sibling of redirected sessions file (so
        // isolated profiles like Flux Check.app never write into the user's real file).
        assert_eq!(
            titles_path_for(
                Some("/tmp/custom-titles.json".into()),
                Some("/tmp/profile/agent-sessions.json".into()),
                true,
                true,
                home.clone(),
            ),
            Some(PathBuf::from("/tmp/custom-titles.json"))
        );
        assert_eq!(
            titles_path_for(
                None,
                Some("/tmp/profile/agent-sessions.json".into()),
                false,
                false,
                home.clone(),
            ),
            Some(PathBuf::from("/tmp/profile/agent-titles.json"))
        );
        assert_eq!(titles_path_for(None, None, true, false, home.clone()), None);
        assert_eq!(titles_path_for(None, None, false, true, home.clone()), None);
        assert_eq!(
            titles_path_for(None, None, false, false, home),
            Some(crate::base::settings::support_file(
                "/Users/me",
                "agent-titles.json"
            ))
        );
    }

    fn tempfile_dir() -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "flux-claude-history-{}-{}",
            std::process::id(),
            now_seconds()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }
}
