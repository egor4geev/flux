use std::path::{Path, PathBuf};
use std::sync::Arc;

use flux_agent::{EntryId, EntryKind, FileRestore};

/// Codex supplies explicit after-images, including absence for deletion. Other providers
/// can have unknown after-images and retain the existing confirmation workflow.
pub(crate) fn guard_root(info: &flux_agent::SessionInfo) -> Option<PathBuf> {
    (info.agent_id.as_str() == "chatgpt").then(|| info.cwd.clone())
}

/// A missing file, unreadable file and unsafe path are three different cases.
pub(crate) fn current(root: Option<&Path>, path: &Path) -> Result<Option<String>, ()> {
    if let Some(root) = root
        && flux_agent::project_file(root, path).as_deref() != Some(path)
    {
        return Err(());
    }
    match std::fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(_) => Err(()),
    }
}

pub(crate) fn to_restore(files: Vec<FileRestore>, root: Option<&Path>) -> Vec<FileRestore> {
    files
        .into_iter()
        .filter(|file| current(root, &file.path).as_ref() != Ok(&file.before))
        .collect()
}

pub(crate) fn changed_since(file: &FileRestore, root: Option<&Path>) -> bool {
    match current(root, &file.path) {
        Ok(None) if root.is_none() => false,
        Ok(disk) => disk != file.after,
        Err(_) => true,
    }
}

/// Recheck *after* the confirmation, on the worker that writes the files. A conflict
/// blocks the entire group, including the other half of a move.
pub(crate) fn restore_files(files: &[FileRestore], root: Option<&Path>) -> Vec<String> {
    let jobs: Vec<_> = files
        .iter()
        .map(|file| (file.path.clone(), file.before.as_deref().map(Arc::from)))
        .collect();
    if root.is_some() {
        for file in files {
            let temporary = file.path.with_file_name(format!(
                ".{}.flux-tmp",
                file.path.file_name().unwrap_or_default().to_string_lossy()
            ));
            if changed_since(file, root)
                || (file.before.is_some()
                    && !matches!(temporary.symlink_metadata(), Err(error) if error.kind() == std::io::ErrorKind::NotFound))
            {
                return vec![file.path.display().to_string()];
            }
        }
    }
    crate::services::hub::restore_originals(&jobs)
}

/// The name and input of the tool call `id` under `entry` (subagents' calls too).
pub(in crate::ui::turns::edits) fn find_tool(
    entry: &flux_agent::Entry,
    id: EntryId,
) -> Option<(String, serde_json::Value)> {
    let EntryKind::Tool(tool) = &entry.kind else {
        return None;
    };
    if entry.id == id {
        return Some((tool.name.clone(), tool.input.clone()));
    }
    tool.children.iter().find_map(|child| find_tool(child, id))
}

pub(in crate::ui::turns::edits) fn file_name(path: &Path) -> String {
    path.file_name().map_or_else(
        || path.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    )
}

/// A path for the question: from the project's root when it's inside.
pub(in crate::ui::turns::edits) fn relative(path: &Path, root: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .display()
        .to_string()
}
