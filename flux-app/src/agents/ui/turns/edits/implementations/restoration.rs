use std::path::{Path, PathBuf};
use std::sync::Arc;

use flux_agent::{EntryId, EntryKind, FileRestore};

/// The files a rollback puts back: a file that is as it was before already (rolled back, a new
/// file gone) has nothing to lose and nothing to put back. The chat asks about them first; the hub
/// of remote work checks ([`changed_since`]) and rolls back without a dialog — its plugin has asked
/// the user (API 0.6).
pub(crate) fn to_restore(files: Vec<FileRestore>) -> Vec<FileRestore> {
    files
        .into_iter()
        .filter(|file| std::fs::read_to_string(&file.path).ok() != file.before)
        .collect()
}

/// Whether the file changed on disk after Claude's last edit (by the user, a later turn): putting
/// it back loses that too.
pub(crate) fn changed_since(file: &FileRestore) -> bool {
    let disk = std::fs::read_to_string(&file.path).ok();
    match (&disk, &file.after) {
        // The file Claude's edit created is gone already: nothing to lose.
        (None, _) => false,
        (Some(disk), Some(after)) => disk != after,
        (Some(_), None) => true,
    }
}

/// What [`crate::git::commit_panel::restore_originals`] writes back: each file's text before Claude;
/// `None` — Claude created it (to the Trash).
pub(crate) fn restore_jobs(files: &[FileRestore]) -> Vec<(PathBuf, Option<Arc<str>>)> {
    files
        .iter()
        .map(|file| (file.path.clone(), file.before.as_deref().map(Arc::from)))
        .collect()
}

/// The name and input of the tool call `id` under `entry` (subagents' calls too).
pub(in crate::agents::ui::turns::edits) fn find_tool(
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

pub(in crate::agents::ui::turns::edits) fn file_name(path: &Path) -> String {
    path.file_name().map_or_else(
        || path.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    )
}

/// A path for the question: from the project's root when it's inside.
pub(in crate::agents::ui::turns::edits) fn relative(path: &Path, root: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .display()
        .to_string()
}
