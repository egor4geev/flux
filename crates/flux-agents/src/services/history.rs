//! Session files, custom titles and deletion.
//!
//! - The open sessions of a project ([`OpenSessions`]: the chats in the editor's tabs) are kept in `~/Library/Application Support/flux/claude-sessions.json`
//!   (`FLUX_CLAUDE_SESSIONS_FILE`; in scenarios without it — neither read nor written), written
//!   whenever they change ([`crate::AgentStore::persist`]).
//!
//! [`OpenSessions`]: crate::api::OpenSessions

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::{fs, io};

use flux_agent::{AgentError, AgentFactory, AgentId, AgentSettings, SavedSession};

use crate::model::drafts::DraftKey;
use crate::model::history::{
    ConsoleState, OpenSessions, TitlesByAgent, key, parse, parse_console, parse_titles, serialize,
    serialize_console, serialize_titles,
};
use crate::services::{chat_boards, drafts};

/// Deletes a saved session with its own agent's factory, then forgets its custom title (the history
/// popup runs it in the background).
pub(crate) fn delete_session(
    factory: Arc<dyn AgentFactory>,
    agent_settings: AgentSettings,
    cwd: PathBuf,
    agent_id: AgentId,
    id: String,
) -> Result<(), AgentError> {
    let result = factory.delete_session(&agent_settings, &cwd, &id);
    if result.is_ok() {
        forget_session_title(agent_id.as_str(), &id);
        super::chat_progress::forget(&cwd, agent_id.as_str(), &id);
        chat_boards::forget(&cwd, agent_id.as_str(), &id);
        flux_board::BoardPermissionsStore::open_default().forget_chat_session(
            &key(&cwd),
            agent_id.as_str(),
            &id,
        );
        drafts::change(|book| book.forget(&DraftKey::Chat(id)));
    }
    result
}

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

fn store_path() -> Option<PathBuf> {
    store_path_for(
        std::env::var_os("FLUX_AGENT_SESSIONS_FILE")
            .or_else(|| std::env::var_os("FLUX_CLAUDE_SESSIONS_FILE")),
        std::env::var_os("FLUX_SCENARIO").is_some(),
        flux_platform::paths::home().map(std::ffi::OsString::from),
    )
}

/// Where the looks of the plugins' answered steps are kept: next to the open sessions' file.
pub fn plugin_steps_path() -> Option<PathBuf> {
    // Tests never touch the user's files.
    if cfg!(test) {
        return None;
    }
    store_path().map(|file| file.with_file_name("agent-plugin-steps.json"))
}

/// Where the messages being written are kept: next to the open sessions' file.
pub(in crate::services) fn drafts_path() -> Option<PathBuf> {
    // Tests never touch the user's files.
    if cfg!(test) {
        return None;
    }
    store_path().map(|file| file.with_file_name("agent-drafts.json"))
}

/// Where per-chat persisted board decks live: sibling `chat-boards/` next to `agent-sessions.json`.
pub(in crate::services) fn chat_boards_dir() -> Option<PathBuf> {
    let explicit = std::env::var_os("FLUX_CHAT_BOARDS_DIR");
    let sessions_file = std::env::var_os("FLUX_AGENT_SESSIONS_FILE")
        .or_else(|| std::env::var_os("FLUX_CLAUDE_SESSIONS_FILE"));
    chat_boards::dir_for(
        explicit,
        sessions_file,
        cfg!(test),
        std::env::var_os("FLUX_SCENARIO").is_some(),
        flux_platform::paths::home().map(std::ffi::OsString::from),
    )
}

/// Legacy path for plugin steps (`claude-plugin-steps.json`), read once if the new file is absent.
pub fn legacy_plugin_steps_path() -> Option<PathBuf> {
    if cfg!(test) {
        return None;
    }
    store_path().map(|file| file.with_file_name("claude-plugin-steps.json"))
}

fn console_path() -> Option<PathBuf> {
    file_path_for(
        "agent-console.json",
        std::env::var_os("FLUX_AGENT_CONSOLE_FILE")
            .or_else(|| std::env::var_os("FLUX_CLAUDE_CONSOLE_FILE")),
        std::env::var_os("FLUX_SCENARIO").is_some(),
        flux_platform::paths::home().map(std::ffi::OsString::from),
    )
}

fn titles_path() -> Option<PathBuf> {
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
fn read_with_legacy<T>(file: &Path, legacy_name: &str, reader: impl Fn(&Path) -> T) -> T {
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
fn file_path_for(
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
    if state.is_empty() {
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

/// Through a temporary file next to the target and a `rename`: never half-written; the process id
/// in its name keeps two Flux windows apart.
pub(in crate::services) fn write(file: &Path, text: &str) -> io::Result<()> {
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

// --- Flux-managed custom session titles (for agents without native `rename_session`) ---

/// Serializes read-modify-write updates to `agent-titles.json` across threads of this process.
static TITLES_LOCK: Mutex<()> = Mutex::new(());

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
fn forget_session_title(agent_id: &str, session_id: &str) {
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::history::{SessionPlace, now_seconds};
    use std::time::UNIX_EPOCH;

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
    fn the_file_is_explicit_or_in_application_support_outside_scenarios() {
        let home = Some(OsString::from("/Users/me"));
        assert_eq!(
            store_path_for(Some("/tmp/s.json".into()), true, home.clone()),
            Some(PathBuf::from("/tmp/s.json"))
        );
        assert_eq!(store_path_for(None, true, home.clone()), None);
        assert_eq!(
            store_path_for(None, false, home.clone()),
            Some(flux_base::settings::support_file(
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
            Some(flux_base::settings::support_file(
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
            ..ConsoleState::default()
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
                    ..ConsoleState::default()
                }
            )])
        );
        assert_eq!(
            file_path_for("agent-console.json", None, false, Some("/Users/me".into())),
            Some(flux_base::settings::support_file(
                "/Users/me",
                "agent-console.json"
            ))
        );
        fs::remove_dir_all(dir).ok();
    }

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
