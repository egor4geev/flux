//! Saved conversations, edit points, restored files, shell commands, worktree paths and the unload timeout.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use flux_agent::shell::{self, ShellCommand, ShellEvent};
use flux_agent::{AgentFactory, AgentSettings, ChangedFile, EntryId, Session};
use futures::channel::mpsc::UnboundedReceiver;

use crate::model::session::{EditPoint, UNLOAD_AFTER};

/// Reads a saved conversation in the background and keeps the session id on failure.
pub(crate) fn load_session(
    factory: Arc<dyn AgentFactory>,
    settings: AgentSettings,
    cwd: PathBuf,
    session_id: String,
    parent: Option<String>,
) -> Result<Session, (String, String)> {
    let mut session = match factory.load_session(&settings, &cwd, &session_id) {
        Ok(session) => session,
        Err(err) => return Err((session_id, err.to_string())),
    };
    // Read the project's links once, only for a transcript with potential child replies.
    let mut links = None;
    crate::model::session::restore_mailbox_prompts(&mut session, parent.as_deref(), |child| {
        links
            .get_or_insert_with(|| crate::history::load_console(&cwd).session_parents)
            .get(child)
            == Some(&session_id)
    });
    Ok(session)
}

/// Looks up the edited message's parent in the background to find the restart point.
pub(crate) fn find_edit_point(
    factory: Arc<dyn AgentFactory>,
    settings: AgentSettings,
    cwd: PathBuf,
    session_id: String,
    uuid: String,
    id: EntryId,
    missing: String,
) -> Result<EditPoint, String> {
    match factory.message_parent(&settings, &cwd, &session_id, &uuid) {
        Ok(Some(resume_at)) => Ok(EditPoint {
            from: id,
            resume_at,
        }),
        Ok(None) => Err(missing),
        Err(err) => Err(err.to_string()),
    }
}

/// Compares a restored file on disk with its original contents on the caller's thread.
pub(crate) fn matches_original(path: &Path, file: &ChangedFile) -> bool {
    let disk = std::fs::read_to_string(path).ok();
    disk.as_deref() == file.original.as_deref()
}

/// Starts a shell command with the login environment on a background thread.
pub(crate) fn spawn_shell(
    line: String,
    cwd: PathBuf,
    shell_program: String,
) -> std::io::Result<(ShellCommand, UnboundedReceiver<ShellEvent>)> {
    shell::spawn(&line, &cwd, &shell_program, Some(flux_plugin::login_env()))
}

pub(crate) fn path_stays_inside_worktree(
    raw: &std::path::Path,
    worktree_root: &std::path::Path,
) -> bool {
    let Ok(canon_root) = std::fs::canonicalize(worktree_root) else {
        return false;
    };
    let joined = if raw.is_absolute() {
        raw.to_path_buf()
    } else {
        canon_root.join(raw)
    };
    let mut normalized = PathBuf::new();
    for comp in joined.components() {
        match comp {
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir => {
                if !normalized.pop() {
                    return false;
                }
            }
            other => normalized.push(other),
        }
    }
    // Canonicalize the nearest existing ancestor to defeat symlink escapes.
    let mut probe = normalized.as_path();
    let mut tail = Vec::new();
    let resolved = loop {
        if let Ok(canon) = std::fs::canonicalize(probe) {
            let mut full = canon;
            for seg in tail.into_iter().rev() {
                full.push(seg);
            }
            break full;
        }
        let Some(name) = probe.file_name() else {
            return false;
        };
        tail.push(name.to_os_string());
        let Some(parent) = probe.parent() else {
            return false;
        };
        probe = parent;
    };
    resolved == canon_root || resolved.starts_with(&canon_root)
}

/// Default unload timeout (`UNLOAD_AFTER`), or seconds from `FLUX_CHAT_UNLOAD_SECS` in a scenario
/// build.
pub fn unload_after() -> Duration {
    #[cfg(feature = "scenario")]
    if let Some(secs) = std::env::var("FLUX_CHAT_UNLOAD_SECS")
        .ok()
        .and_then(|secs| secs.trim().parse::<u64>().ok())
    {
        return Duration::from_secs(secs);
    }
    UNLOAD_AFTER
}
