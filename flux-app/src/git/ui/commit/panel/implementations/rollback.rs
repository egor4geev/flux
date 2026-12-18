//! Rolling changes back, and putting files back as they were before Claude.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use flux_git::FileStatus;
use gpui::{App, AsyncApp, Entity, Window};

use crate::base::dialog::Dialog;
use crate::base::notifications::Notification;
use crate::git::ui::commit::panel::{LISTED_FILES, file_name};
use crate::git::{Change, GitStore};
use crate::i18n::{tr, trf, trn};

/// Asks about rolling back `changes` (untracked files are not rolled back) and does it: git puts
/// the files back, the open documents follow them (one undoable edit each, then saved), and
/// `on_removed` gets the files that are gone from disk.
pub(crate) fn confirm_rollback(
    git: Entity<GitStore>,
    changes: Vec<Change>,
    window: &mut Window,
    cx: &mut App,
    on_removed: impl FnOnce(Vec<PathBuf>, &mut App) + 'static,
) {
    let changes: Vec<Change> = changes
        .into_iter()
        .filter(|change| change.status != FileStatus::Untracked)
        .collect();
    if changes.is_empty() {
        return;
    }
    let added = changes
        .iter()
        .any(|change| matches!(change.status, FileStatus::Added | FileStatus::Renamed));
    let question = match changes.as_slice() {
        [change] => trf("Roll back changes in “{0}”?", &[&file_name(&change.path)]),
        _ => trf(
            "Roll back changes {0}?",
            &[&trn(changes.len(), "in {n} file", "in {n} files")],
        ),
    };
    let mut files = changes
        .iter()
        .take(LISTED_FILES)
        .map(|change| change.relative.clone())
        .collect::<Vec<_>>()
        .join("\n");
    if changes.len() > LISTED_FILES {
        files.push('\n');
        files.push_str(&trf("and {0} more", &[&(changes.len() - LISTED_FILES)]));
    }
    let mut message = tr("The files return to their last committed state.").to_string();
    if added {
        message.push(' ');
        message.push_str(tr(
            "Added files stay on disk as unversioned, unless you delete them too.",
        ));
    }
    let mut dialog = Dialog::warning(question)
        .message(message)
        .details(files)
        .danger(tr("Rollback"));
    if added {
        dialog = dialog.danger(tr("Rollback and Delete Added"));
    }
    let answer = dialog.cancel(tr("Cancel")).show(window, cx);
    cx.spawn(async move |cx: &mut AsyncApp| {
        let delete_added = match answer.await {
            Some(0) => false,
            Some(1) if added => true,
            _ => return,
        };
        let Ok(task) = git.update(cx, |git, cx| {
            git.rollback(changes.clone(), delete_added, cx)
        }) else {
            return;
        };
        let result = task.await;
        cx.update(|cx| {
            if let Err(err) = result {
                return git.update(cx, |git, cx| {
                    git.notify_error(tr("Rollback failed"), &err, cx)
                });
            }
            let removed = follow_rollback(&git, &changes, cx);
            let message = match changes.as_slice() {
                [change] => trf("Rolled back: {0}", &[&file_name(&change.path)]),
                _ => trf(
                    "Rolled back {0}",
                    &[&trn(changes.len(), "{n} file", "{n} files")],
                ),
            };
            git.update(cx, |git, cx| git.notify(Notification::success(message), cx));
            if !removed.is_empty() {
                on_removed(removed, cx);
            }
        })
        .ok();
    })
    .detach();
}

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

/// Open documents of rolled-back files take the content from disk (one edit, saved state); the files
/// that are gone are returned.
pub(in crate::git::ui::commit::panel) fn follow_rollback(
    git: &Entity<GitStore>,
    changes: &[Change],
    cx: &mut App,
) -> Vec<PathBuf> {
    let mut paths: Vec<PathBuf> = Vec::new();
    for change in changes {
        paths.push(change.path.clone());
        paths.extend(change.orig_path.clone());
    }
    let mut removed = Vec::new();
    let editors = git.read(cx).editors();
    for path in &paths {
        let Ok(content) = std::fs::read_to_string(path) else {
            if !path.exists() {
                removed.push(path.clone());
            }
            continue;
        };
        for editor in &editors {
            if editor.read(cx).document.path() != Some(path.as_path()) {
                continue;
            }
            editor.update(cx, |editor, cx| editor.reload(&content, cx));
        }
    }
    removed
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
