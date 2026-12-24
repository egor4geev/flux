use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{Value, json};

use crate::project::api::{SavedChat, SavedTab, Tabs};
use crate::project::model::tab_places::{parse_place, put_place};
use crate::project::model::task_contexts::Saved;
use crate::project::services::task_contexts::{read, store_path, write};

/// A project keeps this many contexts at most: the ones saved longest ago go first.
const MAX_CONTEXTS: usize = 50;

// --- The file ---

thread_local! {
    /// A scenario's contexts without `FLUX_CONTEXTS_FILE`: neither read nor written.
    static MEMORY: RefCell<HashMap<PathBuf, Vec<Saved>>> = RefCell::new(HashMap::new());
}

/// The project's contexts, newest first.
pub(in crate::project) fn load(root: &Path) -> Vec<Saved> {
    let mut contexts = match store_path() {
        Some(file) => parse_list(&read(&file)["projects"][key(root)]),
        None => MEMORY.with_borrow(|memory| memory.get(root).cloned().unwrap_or_default()),
    };
    contexts.sort_by_key(|saved| std::cmp::Reverse(saved.saved_at));
    contexts
}

pub(in crate::project) fn find(root: &Path, key: &str) -> Option<Saved> {
    load(root).into_iter().find(|saved| saved.key == key)
}

/// Saves a context (replacing the one with its key): first in the list, the oldest beyond
/// [`MAX_CONTEXTS`] forgotten.
pub(in crate::project) fn put(root: &Path, saved: Saved) {
    let mut contexts = load(root);
    contexts.retain(|known| known.key != saved.key);
    contexts.insert(0, saved);
    contexts.truncate(MAX_CONTEXTS);
    store(root, contexts);
}

pub(in crate::project) fn remove(root: &Path, key: &str) {
    let mut contexts = load(root);
    let before = contexts.len();
    contexts.retain(|known| known.key != key);
    if contexts.len() != before {
        store(root, contexts);
    }
}

fn store(root: &Path, contexts: Vec<Saved>) {
    let Some(file) = store_path() else {
        MEMORY.with_borrow_mut(|memory| {
            memory.insert(root.to_path_buf(), contexts);
        });
        return;
    };
    let mut value = read(&file);
    if !value["projects"].is_object() {
        value["projects"] = json!({});
    }
    let list: Vec<Value> = contexts.iter().map(context_json).collect();
    if list.is_empty() {
        if let Some(projects) = value["projects"].as_object_mut() {
            projects.remove(&key(root));
        }
    } else {
        value["projects"][key(root)] = Value::Array(list);
    }
    if let Err(error) = write(&file, &value) {
        eprintln!("flux: {}: {error}", file.display());
    }
}

pub(in crate::project) fn key(root: &Path) -> String {
    root.to_string_lossy().into_owned()
}

pub(in crate::project) fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs())
}

/// `{"key", "plugin", "title", "saved_at", "tabs": [{"path", "line", "column", "scroll"}],
/// "active", "chats": [{"session", "title"}], "active_chat"}`.
pub(in crate::project) fn context_json(saved: &Saved) -> Value {
    let tabs: Vec<Value> = saved
        .tabs
        .files
        .iter()
        .map(|tab| {
            let mut value = json!({
                "path": tab.path.to_string_lossy(),
                "line": tab.line,
                "column": tab.column,
                "scroll": tab.scroll,
            });
            put_place(&mut value, tab.area, tab.shown, tab.pinned);
            value
        })
        .collect();
    let chats: Vec<Value> = saved
        .tabs
        .chats
        .iter()
        .map(|chat| json!({ "session": chat.session, "title": chat.title }))
        .collect();
    json!({
        "key": saved.key,
        "plugin": saved.plugin,
        "title": saved.title,
        "saved_at": saved.saved_at,
        "tabs": tabs,
        "active": saved.tabs.active,
        "chats": chats,
        "active_chat": saved.tabs.active_chat,
    })
}

/// The contexts of a project; what doesn't fit is skipped.
pub(in crate::project) fn parse_list(value: &Value) -> Vec<Saved> {
    value
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(parse_context)
        .collect()
}

fn parse_context(value: &Value) -> Option<Saved> {
    let key = value["key"].as_str()?.to_string();
    let title = value["title"].as_str()?.to_string();
    let files: Vec<SavedTab> = value["tabs"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|tab| {
            let (area, shown, pinned) = parse_place(tab);
            Some(SavedTab {
                area,
                shown,
                pinned,
                path: PathBuf::from(tab["path"].as_str()?),
                line: tab["line"].as_u64().unwrap_or(0) as usize,
                column: tab["column"].as_u64().unwrap_or(0) as usize,
                scroll: tab["scroll"].as_f64().unwrap_or(0.) as f32,
            })
        })
        .collect();
    let active = value["active"]
        .as_u64()
        .map(|index| index as usize)
        .filter(|&index| index < files.len());
    let chats = value["chats"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|chat| {
            Some(SavedChat {
                session: chat["session"].as_str()?.to_string(),
                title: chat["title"].as_str().unwrap_or_default().to_string(),
            })
        })
        .collect();
    Some(Saved {
        key,
        plugin: value["plugin"].as_str().map(str::to_string),
        title,
        saved_at: value["saved_at"].as_u64().unwrap_or(0),
        tabs: Tabs {
            files,
            active,
            chats,
            active_chat: value["active_chat"].as_str().map(str::to_string),
        },
    })
}

#[cfg(test)]
pub(in crate::project::model::task_contexts) mod tests {
    use super::*;

    pub(in crate::project) fn saved(key: &str, at: u64) -> Saved {
        Saved {
            key: key.into(),
            plugin: key.starts_with("plugin:").then(|| "flux.yandex".into()),
            title: key.rsplit(':').next().unwrap().into(),
            saved_at: at,
            tabs: Tabs {
                files: vec![SavedTab {
                    path: "/p/src/main.rs".into(),
                    line: 12,
                    column: 4,
                    scroll: 3.5,
                    area: crate::project::api::TabArea::Left,
                    shown: true,
                    pinned: false,
                }],
                active: Some(0),
                chats: vec![SavedChat {
                    session: "5f0c".into(),
                    title: "Fix the sign-in".into(),
                }],
                active_chat: None,
            },
        }
    }

    #[test]
    fn contexts_go_through_json() {
        let original = saved("plugin:flux.yandex:TRACK-142", 1_760_000_000);
        let value = context_json(&original);
        assert_eq!(parse_context(&value), Some(original));
        // What doesn't fit is skipped: a tab without a path, an active one out of range.
        let value = json!({
            "key": "user:a",
            "title": "a",
            "tabs": [{"line": 1}, {"path": "/p/b.rs"}],
            "active": 5,
        });
        let parsed = parse_context(&value).unwrap();
        assert_eq!(parsed.tabs.files.len(), 1);
        assert_eq!(parsed.tabs.active, None);
        assert_eq!(parsed.plugin, None);
        assert!(parse_context(&json!({"title": "no key"})).is_none());
    }
}
