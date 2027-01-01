//! Per-chat session board persistence (`chat-boards/<hash>.json` next to `agent-sessions.json`).
//!
//! Keeps each interactive chat's board deck (ids, titles, HTML, latest data, and placement) across
//! closing/reopening a tab or restarting Flux, isolated by `(project, agent_id, session_id)`.
//! Never stores WebKit state, snapshots, pending pointers, or pending questions.

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};

use flux_board::{Deck, SavedDeck};
use serde_json::Value;

use crate::model::history::key as project_key;
use crate::services::history::chat_boards_dir;

const FORMAT_VERSION: u64 = 1;

// Key by the entire identity, never just the filename. A deck clone shares its immutable
// documents and PNGs. Only a worker materializes HTML strings for serialization.
type Slot = (PathBuf, String, String, String);
type Pending = BTreeMap<Slot, Arc<Deck>>;
static PENDING: Mutex<Pending> = Mutex::new(BTreeMap::new());

fn pending() -> MutexGuard<'static, Pending> {
    PENDING.lock().unwrap_or_else(|error| error.into_inner())
}

fn slot(dir: &Path, project: &Path, agent: &str, session: &str) -> Slot {
    let project = project_key(project);
    (
        file_path(dir, &project, agent, session),
        project,
        agent.into(),
        session.into(),
    )
}

/// Resolves the directory for persisted chat boards: explicit `FLUX_CHAT_BOARDS_DIR` wins;
/// otherwise a sibling `chat-boards` folder next to an explicitly redirected sessions file (so
/// isolated scenarios and profiles never touch the user's real files); otherwise Application
/// Support outside unit tests and scenarios.
pub(in crate::services) fn dir_for(
    explicit: Option<OsString>,
    sessions_file: Option<OsString>,
    in_test: bool,
    scenario: bool,
    home: Option<OsString>,
) -> Option<PathBuf> {
    if let Some(dir) = explicit.filter(|d| !d.is_empty()) {
        return Some(dir.into());
    }
    if let Some(sessions) = sessions_file.filter(|f| !f.is_empty()) {
        return Some(PathBuf::from(sessions).with_file_name("chat-boards"));
    }
    if in_test || scenario {
        return None;
    }
    let home = PathBuf::from(home?);
    Some(flux_platform::paths::support_dir_in(&home).join("chat-boards"))
}

/// Loads the persisted deck for `(project, agent_id, session_id)`, if present and valid.
pub(crate) fn load(project: &Path, agent_id: &str, session_id: &str) -> Option<Deck> {
    let dir = chat_boards_dir()?;
    load_in(&dir, project, agent_id, session_id)
}

/// One background writer per chat. During a burst it only needs the most recent state.
pub(crate) fn queue(
    project: &Path,
    agent: &str,
    session: &str,
    deck: &Deck,
) -> Option<impl FnOnce() + Send + 'static + use<>> {
    enqueue(&chat_boards_dir()?, project, agent, session, deck)
}

fn enqueue(
    dir: &Path,
    project: &Path,
    agent: &str,
    session: &str,
    deck: &Deck,
) -> Option<impl FnOnce() + Send + 'static + use<>> {
    if agent.is_empty() || session.is_empty() {
        return None;
    }
    let key = slot(dir, project, agent, session);
    let first = pending()
        .insert(key.clone(), Arc::new(deck.clone()))
        .is_none();
    first.then_some(move || drain(key))
}

/// Finish pending writes before the app drops its executor. A running worker will see
/// that its snapshot has already been committed and skip it.
pub fn flush_chat_boards() {
    super::chat_progress::flush();
    super::chat_taint::flush();
    let keys: Vec<_> = pending().keys().cloned().collect();
    for key in keys {
        drain(key);
    }
}

fn drain(key: Slot) {
    loop {
        let Some(snapshot) = pending().get(&key).cloned() else {
            return;
        };
        let text = snapshot.to_saved().map(|saved| {
            serde_json::to_string(&serde_json::json!({
                "version": FORMAT_VERSION, "project": key.1, "agent_id": key.2,
                "session_id": key.3, "deck": saved,
            }))
        });
        // A large document must never block the UI while it is written. Only the
        // final rename is serialized with deletion and a new generation of the same key.
        let file = &key.0;
        let temp = file.with_extension(format!("{}.{}.tmp", std::process::id(), next_write()));
        let staged = text.map(|result| -> io::Result<()> {
            let text = result?;
            fs::create_dir_all(file.parent().expect("board file has a parent"))?;
            fs::write(&temp, text)
        });
        let mut jobs = pending();
        if !jobs
            .get(&key)
            .is_some_and(|latest| Arc::ptr_eq(latest, &snapshot))
        {
            drop(jobs);
            if staged.is_some() {
                fs::remove_file(&temp).ok();
            }
            continue;
        }
        let result = match staged {
            None => {
                remove(file);
                Ok(())
            }
            Some(result) => result.and_then(|()| fs::rename(&temp, file)),
        };
        jobs.remove(&key);
        drop(jobs);
        if let Err(error) = result {
            fs::remove_file(&temp).ok();
            eprintln!("flux: {}: {error}", file.display());
        }
        return;
    }
}

fn next_write() -> u64 {
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(0);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

/// Removes persisted board data when a chat session is deleted.
pub(crate) fn forget(project: &Path, agent_id: &str, session_id: &str) {
    let Some(dir) = chat_boards_dir() else {
        return;
    };
    forget_in(&dir, project, agent_id, session_id);
}

fn load_in(dir: &Path, project: &Path, agent_id: &str, session_id: &str) -> Option<Deck> {
    if agent_id.is_empty() || session_id.is_empty() {
        return None;
    }
    let key = slot(dir, project, agent_id, session_id);
    let queued = pending().get(&key).cloned();
    if let Some(deck) = queued {
        // A tab can be reopened before the worker reaches the filesystem.
        return deck.to_saved().map(Deck::from_saved);
    }
    let (file, project, _, _) = key;
    let text = match fs::read_to_string(&file) {
        Ok(text) => text,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return None,
        Err(error) => {
            eprintln!("flux: {}: {error}", file.display());
            return None;
        }
    };
    let mut value: Value = serde_json::from_str(&text).ok()?;
    if value.get("version").and_then(Value::as_u64) != Some(FORMAT_VERSION) {
        return None;
    }
    if value.get("project").and_then(Value::as_str) != Some(project.as_str())
        || value.get("agent_id").and_then(Value::as_str) != Some(agent_id)
        || value.get("session_id").and_then(Value::as_str) != Some(session_id)
    {
        return None;
    }
    let mut deck = value.get_mut("deck")?.take();
    // A damaged entry must not hide intact pages from the same chat.
    deck.get_mut("boards")?.as_array_mut()?.retain(|row| {
        ["id", "title", "html"]
            .iter()
            .all(|field| row[*field].is_string())
    });
    let saved: SavedDeck = serde_json::from_value(deck).ok()?;
    let deck = Deck::from_saved(saved);
    deck.has_boards().then_some(deck)
}

#[cfg(test)]
fn save_in(dir: &Path, project: &Path, agent_id: &str, session_id: &str, deck: &Deck) {
    if let Some(save) = enqueue(dir, project, agent_id, session_id, deck) {
        save();
    }
}

fn forget_in(dir: &Path, project: &Path, agent_id: &str, session_id: &str) {
    let key = slot(dir, project, agent_id, session_id);
    let mut jobs = pending();
    jobs.remove(&key);
    remove(&key.0);
}

fn remove(file: &Path) {
    if let Err(error) = fs::remove_file(file)
        && error.kind() != io::ErrorKind::NotFound
    {
        eprintln!("flux: {}: {error}", file.display());
    }
}

pub(super) fn file_path(dir: &Path, project: &str, agent_id: &str, session_id: &str) -> PathBuf {
    let (hi, lo) = slot_hash(project, agent_id, session_id);
    dir.join(format!("{hi:016x}{lo:016x}.json"))
}

/// Deterministic 128-bit FNV-1a pair keyed over `(project, agent_id, session_id)`.
fn slot_hash(project: &str, agent_id: &str, session_id: &str) -> (u64, u64) {
    const PRIME_A: u64 = 0x0000_0100_0000_01b3;
    const PRIME_B: u64 = 0x9e37_79b1_85eb_ca87;
    let mut a: u64 = 0xcbf2_9ce4_8422_2325;
    let mut b: u64 = 0x8422_2325_cbf2_9ce4;
    for part in [
        project.as_bytes(),
        agent_id.as_bytes(),
        session_id.as_bytes(),
    ] {
        for &byte in part {
            a ^= u64::from(byte);
            a = a.wrapping_mul(PRIME_A);
            b = b.wrapping_mul(PRIME_B) ^ u64::from(byte);
        }
        a ^= 0xff;
        a = a.wrapping_mul(PRIME_A);
        b = b.wrapping_mul(PRIME_B) ^ 0xff;
    }
    (a, b)
}

#[cfg(test)]
mod tests {
    use super::*;
    use flux_board::{Document, Placement};
    use serde_json::json;

    use std::sync::atomic::{AtomicU64, Ordering};

    fn test_dir(label: &str) -> PathBuf {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let dir = std::env::temp_dir().join(format!(
            "flux-chat-boards-{label}-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn deck_with(id: &str, title: &str, html: &str, data: Value) -> Deck {
        let mut deck = Deck::default();
        let doc = Document::new(html.into(), data).unwrap();
        deck.show(id.into(), title.into(), doc, true, true).unwrap();
        deck
    }

    #[test]
    fn immediate_reopen_sees_latest_and_deletion_cancels_pending_save() {
        let dir = test_dir("rapid");
        let project = dir.join("demo");
        let mut deck = deck_with("tasks", "Tasks", "<p>Today</p>", json!({"n": 2}));
        let save = enqueue(&dir, &project, "gemini", "chat", &deck).unwrap();
        deck.update("tasks", json!({"n": 7})).unwrap();
        assert!(enqueue(&dir, &project, "gemini", "chat", &deck).is_none());
        let load = || load_in(&dir, &project, "gemini", "chat");
        assert_eq!(load().unwrap().current().unwrap().document().data()["n"], 7);
        save();
        assert_eq!(load().unwrap().current().unwrap().document().data()["n"], 7);
        let late = enqueue(&dir, &project, "gemini", "chat", &deck).unwrap();
        forget_in(&dir, &project, "gemini", "chat");
        late();
        assert!(load().is_none());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn round_trip_separates_projects_agents_and_chats_and_forgets_on_delete() {
        let root = test_dir("isolate");
        let dir = root.join("boards");
        let project_a = root.join("proj-a");
        let project_b = root.join("proj-b");
        fs::create_dir_all(&project_a).unwrap();
        fs::create_dir_all(&project_b).unwrap();

        let mut gemini = deck_with("tasks", "Tasks", "<p>Gemini</p>", json!({"v": 1}));
        gemini
            .update("tasks", json!({"v": 2, "items": ["a"]}))
            .unwrap();
        gemini
            .ask(
                "q1".into(),
                "Pick one".into(),
                vec!["A".into(), "B".into()],
                Some("tasks".into()),
            )
            .unwrap();
        let claude = deck_with("tasks", "Claude Tasks", "<p>Claude</p>", json!({"v": 9}));
        let other_proj = deck_with("tasks", "Other", "<p>Other</p>", json!({"v": 7}));

        save_in(&dir, &project_a, "gemini", "sess-1", &gemini);
        save_in(&dir, &project_a, "claude", "sess-1", &claude);
        save_in(&dir, &project_b, "gemini", "sess-1", &other_proj);

        let restored = load_in(&dir, &project_a, "gemini", "sess-1").expect("gemini board");
        assert_eq!(restored.placement(), Placement::Side);
        assert!(restored.pending_question().is_none());
        let board = restored.current().unwrap();
        assert_eq!(board.id(), "tasks");
        assert_eq!(board.document().html(), "<p>Gemini</p>");
        assert_eq!(board.document().data(), &json!({"v": 2, "items": ["a"]}));
        assert!(!board.is_ready());

        // After reopening, ask_on_board and update_board succeed against the original id.
        let mut reopened = restored;
        assert!(
            reopened
                .ask(
                    "q2".into(),
                    "Still works?".into(),
                    vec!["Yes".into(), "No".into()],
                    Some("tasks".into()),
                )
                .is_ok()
        );
        assert!(reopened.update("tasks", json!({"v": 3})).is_ok());

        // Same session id on another agent stays completely isolated.
        let restored_claude = load_in(&dir, &project_a, "claude", "sess-1").unwrap();
        assert_eq!(
            restored_claude.current().unwrap().document().html(),
            "<p>Claude</p>"
        );

        // Same session id + agent on another project stays completely isolated.
        let restored_b = load_in(&dir, &project_b, "gemini", "sess-1").unwrap();
        assert_eq!(
            restored_b.current().unwrap().document().html(),
            "<p>Other</p>"
        );

        // Other chat in same project has no board.
        assert!(load_in(&dir, &project_a, "gemini", "sess-2").is_none());

        // Deleting a chat removes only that chat's persisted board.
        forget_in(&dir, &project_a, "gemini", "sess-1");
        assert!(load_in(&dir, &project_a, "gemini", "sess-1").is_none());
        assert!(load_in(&dir, &project_a, "claude", "sess-1").is_some());
        assert!(load_in(&dir, &project_b, "gemini", "sess-1").is_some());
        fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn hidden_placement_persists_and_removing_last_board_cleans_up_file() {
        let root = test_dir("hidden");
        let dir = root.join("boards");
        let project = root.join("proj");
        fs::create_dir_all(&project).unwrap();

        let mut deck = deck_with("plan", "Plan", "<p>Hi</p>", json!({}));
        deck.dismiss();
        save_in(&dir, &project, "gemini", "s1", &deck);

        let restored = load_in(&dir, &project, "gemini", "s1").unwrap();
        assert_eq!(restored.placement(), Placement::Hidden);
        assert_eq!(restored.rest_placement(), Placement::Hidden);
        assert_eq!(restored.current().unwrap().id(), "plan");

        // Removing the last board deletes the file on disk.
        let mut empty = restored;
        assert!(empty.remove("plan"));
        save_in(&dir, &project, "gemini", "s1", &empty);
        assert!(load_in(&dir, &project, "gemini", "s1").is_none());
        fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn corrupt_and_mismatched_files_are_ignored_safely() {
        let root = test_dir("corrupt");
        let dir = root.join("boards");
        let project = root.join("proj");
        fs::create_dir_all(&project).unwrap();
        fs::create_dir_all(&dir).unwrap();

        let pkey = project_key(&project);
        let target = file_path(&dir, &pkey, "gemini", "s1");
        fs::write(&target, "not valid json").unwrap();
        assert!(load_in(&dir, &project, "gemini", "s1").is_none());

        // Mismatched envelope identity must be rejected even if placed at the same filename.
        let spoofed = json!({
            "version": 1,
            "project": pkey,
            "agent_id": "claude",
            "session_id": "s1",
            "deck": deck_with("x", "X", "<p>X</p>", json!({})).to_saved().unwrap(),
        });
        fs::write(&target, spoofed.to_string()).unwrap();
        assert!(load_in(&dir, &project, "gemini", "s1").is_none());
        fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn one_malformed_entry_does_not_hide_other_pages() {
        let dir = test_dir("partial");
        let project = dir.join("demo");
        let deck = deck_with("tasks", "Tasks", "<p>Today</p>", json!({"n": 7}));
        save_in(&dir, &project, "gemini", "chat", &deck);
        let file = file_path(&dir, &project_key(&project), "gemini", "chat");
        let mut saved: Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
        saved["deck"]["boards"]
            .as_array_mut()
            .unwrap()
            .insert(0, json!({"id": "bad"}));
        fs::write(file, serde_json::to_vec(&saved).unwrap()).unwrap();
        let recovered = load_in(&dir, &project, "gemini", "chat").unwrap();
        assert_eq!(recovered.boards().len(), 1);
        assert_eq!(recovered.current().unwrap().id(), "tasks");
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn dir_resolution_respects_isolation_boundaries() {
        let home = Some(OsString::from("/Users/me"));
        assert_eq!(
            dir_for(Some("/tmp/boards".into()), None, true, true, home.clone()),
            Some(PathBuf::from("/tmp/boards"))
        );
        assert_eq!(
            dir_for(
                None,
                Some("/tmp/profile/agent-sessions.json".into()),
                true,
                true,
                home.clone(),
            ),
            Some(PathBuf::from("/tmp/profile/chat-boards"))
        );
        assert_eq!(dir_for(None, None, true, false, home.clone()), None);
        assert_eq!(dir_for(None, None, false, true, home.clone()), None);
        assert_eq!(
            dir_for(None, None, false, false, home),
            Some(flux_base::settings::support_file(
                "/Users/me",
                "chat-boards"
            ))
        );
    }
}
