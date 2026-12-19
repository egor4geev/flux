//! The commit window's work outside the process: putting files back as they were before Claude
//! (written atomically, or to the Trash), and the agent's one-shot ask for a commit message.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use flux_agent::{AgentError, AgentFactory, AgentSettings};
use flux_git::Repo;

use crate::git::model::commit::panel::{MessageFile, message_prompt};

/// How many recent subjects show Claude the project's style.
const MESSAGE_EXAMPLES: usize = 10;

/// The model that writes commit messages: quick and cheap.
const MESSAGE_MODEL: &str = "haiku";

/// Puts the files back as they were before Claude (on a background thread): a text is written
/// atomically, a file Claude created goes to the Trash. The errors, as lines.
pub(crate) fn restore_originals(jobs: &[(PathBuf, Option<Arc<str>>)]) -> Vec<String> {
    let mut errors = Vec::new();
    let mut trash = Vec::new();
    for (path, original) in jobs {
        match original {
            Some(text) => {
                if let Err(err) = write_atomically(path, text) {
                    errors.push(format!("{}: {err}", path.display()));
                }
            }
            None if path.exists() => trash.push(path.clone()),
            None => {}
        }
    }
    if !trash.is_empty()
        && let Err(err) = flux_fs::trash(&trash)
    {
        errors.push(err.to_string());
    }
    errors
}

/// Writes a file through a temporary one and a rename, keeping its permissions (as a document's
/// save): a failure leaves the old file whole.
fn write_atomically(path: &Path, text: &str) -> std::io::Result<()> {
    let target =
        flux_platform::path_style::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let permissions = std::fs::metadata(&target)
        .ok()
        .map(|meta| meta.permissions());
    let temp = target.with_file_name(format!(
        ".{}.flux-tmp",
        target.file_name().unwrap_or_default().to_string_lossy()
    ));
    let result = std::fs::write(&temp, text).and_then(|()| {
        if let Some(permissions) = permissions {
            std::fs::set_permissions(&temp, permissions)?;
        }
        std::fs::rename(&temp, &target)
    });
    if result.is_err() {
        std::fs::remove_file(&temp).ok();
    }
    result
}

/// The commit message from the agent's one-shot ask: the repository's recent subjects and the
/// files go into the request; runs in the commit window's background task.
pub(in crate::git) fn ask_commit_message(
    repo: Repo,
    files: Vec<MessageFile>,
    factory: Arc<dyn AgentFactory>,
    agent_settings: AgentSettings,
    stop: Arc<AtomicBool>,
) -> Result<String, AgentError> {
    let subjects = flux_git::recent_messages(&repo, MESSAGE_EXAMPLES).unwrap_or_default();
    let prompt = message_prompt(&files, &subjects);
    let model = (factory.descriptor().id.as_str() == "claude").then_some(MESSAGE_MODEL);
    factory.ask(&agent_settings, &repo.work_dir, &prompt, model, &stop)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rollback_writes_the_text_before_claude() {
        let dir = std::env::temp_dir().join(format!("flux-claude-rollback-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("a.rs");
        std::fs::write(&path, "changed by Claude\n").unwrap();
        let missing = dir.join("gone.rs");
        let errors = restore_originals(&[
            (path.clone(), Some(Arc::from("before\r\n"))),
            // Created by Claude and already gone: nothing to do.
            (missing.clone(), None),
        ]);
        assert!(errors.is_empty(), "{errors:?}");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "before\r\n");
        assert!(!missing.exists());
        // No temporary file is left next to it.
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
        std::fs::remove_dir_all(&dir).ok();
    }
}
