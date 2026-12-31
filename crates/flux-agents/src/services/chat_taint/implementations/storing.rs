use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use crate::api::TaintSource;
use crate::model::history::key;
use crate::services::chat_progress;
use crate::services::chat_taint::SavedTaint;

/// What isn't on the disk yet, by its file; none — the file goes.
static QUEUED: Mutex<BTreeMap<PathBuf, Option<SavedTaint>>> = Mutex::new(BTreeMap::new());

/// A file longer than this isn't one of ours.
const MAX_BYTES: u64 = 64 * 1024;

/// Remembers for the chat where the text came from; none — the chat is deleted. [`flush`] writes it.
pub(crate) fn queue(cwd: &Path, agent: &str, chat: &str, source: Option<TaintSource>) {
    let project = key(cwd);
    let Some(file) = file(&project, agent, chat) else {
        return;
    };
    let saved = source.map(|source| SavedTaint {
        project,
        agent: agent.into(),
        chat: chat.into(),
        source,
    });
    let mut queued = QUEUED.lock().unwrap_or_else(|error| error.into_inner());
    queued.insert(file, saved);
}

/// Where the chat has text of other people from; none — it hasn't any. A file that can't be read
/// counts as if it had: whoever spoiled it wins nothing. Reads the disk.
pub(crate) fn load(cwd: &Path, agent: &str, chat: &str) -> Option<TaintSource> {
    let project = key(cwd);
    let file = file(&project, agent, chat)?;
    let queued = QUEUED.lock().unwrap_or_else(|error| error.into_inner());
    let queued = queued.get(&file).cloned();
    let saved = match queued {
        Some(saved) => saved?,
        None => {
            let known = fs::metadata(&file).ok()?;
            match read(&file).filter(|_| known.len() <= MAX_BYTES) {
                Some(saved) => saved,
                None => return Some(TaintSource::Web),
            }
        }
    };
    let ours = saved.project == project && saved.agent == agent && saved.chat == chat;
    ours.then_some(saved.source)
}

/// Writes what is queued.
pub(crate) fn flush() {
    static WRITER: Mutex<()> = Mutex::new(());
    let _writer = WRITER.lock().unwrap_or_else(|error| error.into_inner());
    chat_progress::drain(&QUEUED);
}

fn read(file: &Path) -> Option<SavedTaint> {
    serde_json::from_slice(&fs::read(file).ok()?).ok()
}

fn file(project: &str, agent: &str, chat: &str) -> Option<PathBuf> {
    Some(chat_progress::path(project, agent, chat)?.with_extension("taint"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_says_whose_it_is() {
        let folder = std::env::temp_dir().join(format!("flux-chat-taint-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let file = folder.join("chat.taint");
        let saved = SavedTaint {
            project: "/shop".into(),
            agent: "gemini".into(),
            chat: "7".into(),
            source: TaintSource::Plugin("Tracker".into()),
        };
        fs::write(&file, serde_json::to_string(&saved).unwrap()).unwrap();
        assert_eq!(read(&file), Some(saved));
        fs::write(&file, "spoiled").unwrap();
        assert_eq!(read(&file), None);
        fs::remove_file(&file).unwrap();
        fs::remove_dir(&folder).unwrap();
    }
}
