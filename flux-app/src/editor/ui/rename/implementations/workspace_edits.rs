//! Applying a server's edits: grouped by file, in texts open, the summary.

use std::io;
use std::path::PathBuf;

use flux_lsp::lsp_types::notification::DidChangeWatchedFiles;
use flux_lsp::lsp_types::{
    DidChangeWatchedFilesParams, FileChangeType, FileEvent, TextEdit, WorkspaceEdit,
};
use flux_lsp::{LanguageServer, position};
use gpui::prelude::*;
use gpui::{Context, Entity, Window};

use crate::base::notification_center::NotificationGroup;
use crate::base::notifications::Notification;
use crate::editor::Editor;
use crate::editor::model::rename::document_edits;
use crate::editor::navigation::canonical;
use crate::editor::services::rename::apply_to_file;
use crate::i18n::{trf, trn};
use crate::workspace::Workspace;

/// Applies a workspace edit: open documents through their editors (one undo step each), other
/// files on disk in the background; the status bar reports the result. `Err` — nothing was applied
/// (the edit creates, renames, or deletes files, which is not supported).
pub(crate) fn apply_workspace_edit(
    workspace: &mut Workspace,
    edit: &WorkspaceEdit,
    server: LanguageServer,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) -> Result<(), String> {
    let files = group_by_file(flux_lsp::edit::workspace_files(edit)?);
    let editors: Vec<(PathBuf, Entity<Editor>)> = workspace
        .editors(cx)
        .into_iter()
        .filter_map(|editor| {
            let path = canonical(editor.read(cx).document.path()?);
            Some((path, editor))
        })
        .collect();
    let mut in_editors = 0;
    let mut on_disk = Vec::new();
    for (path, batches) in files {
        let key = canonical(&path);
        let open = editors
            .iter()
            .find(|(open, _)| *open == key)
            .map(|(_, editor)| editor.clone());
        match open {
            Some(editor) => {
                editor.update(cx, |editor, cx| {
                    let document = &editor.document;
                    let changes = document_edits(document.text(), &batches, document.line_ending());
                    editor.replace_ranges(changes, cx);
                });
                in_editors += 1;
            }
            None => on_disk.push((path, batches)),
        }
    }
    let written = cx.background_spawn(async move {
        on_disk
            .into_iter()
            .map(|(path, batches)| {
                let result = apply_to_file(&path, &batches);
                (path, result)
            })
            .collect::<Vec<_>>()
    });
    cx.spawn_in(window, async move |this, cx| {
        let written = written.await;
        let changed: Vec<FileEvent> = written
            .iter()
            .filter(|(_, result)| result.is_ok())
            .map(|(path, _)| FileEvent {
                uri: position::uri_from_path(path),
                typ: FileChangeType::CHANGED,
            })
            .collect();
        let message = summary(in_editors + changed.len(), &written);
        let failed = written.iter().any(|(_, result)| result.is_err());
        // The server reads files it doesn't have open from disk: they changed under it.
        if !changed.is_empty() {
            server
                .notify::<DidChangeWatchedFiles>(DidChangeWatchedFilesParams { changes: changed });
        }
        // Files that couldn't be written are a problem to come back to: a notification.
        this.update(cx, |this, cx| {
            if failed {
                let notification =
                    Notification::warning(message).group(NotificationGroup::LanguageServers);
                this.notify(notification, cx)
            } else {
                this.show_message(message.into(), cx)
            }
        })
        .ok();
    })
    .detach();
    Ok(())
}

/// A file may come several times (`documentChanges`), each batch of edits relative to the text
/// after the previous ones: the batches are grouped per file, in order.
pub(crate) fn group_by_file(
    files: Vec<(PathBuf, Vec<TextEdit>)>,
) -> Vec<(PathBuf, Vec<Vec<TextEdit>>)> {
    let mut grouped: Vec<(PathBuf, PathBuf, Vec<Vec<TextEdit>>)> = Vec::new();
    for (path, edits) in files {
        let key = canonical(&path);
        match grouped.iter_mut().find(|(_, other, _)| *other == key) {
            Some((_, _, batches)) => batches.push(edits),
            None => grouped.push((path, key, vec![edits])),
        }
    }
    grouped
        .into_iter()
        .map(|(path, _, batches)| (path, batches))
        .collect()
}

/// "Renamed in 3 files", with the files that couldn't be written.
fn summary(changed: usize, written: &[(PathBuf, io::Result<()>)]) -> String {
    let renamed = trf(
        "Renamed {0}",
        &[&trn(changed, "in {n} file", "in {n} files")],
    );
    let failed: Vec<String> = written
        .iter()
        .filter_map(|(path, result)| {
            let error = result.as_ref().err()?;
            let name = path.file_name().map_or_else(
                || path.display().to_string(),
                |n| n.to_string_lossy().into(),
            );
            Some(format!("{name}: {error}"))
        })
        .collect();
    if failed.is_empty() {
        renamed
    } else {
        trf("{0}; not written: {1}", &[&renamed, &failed.join(", ")])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use flux_lsp::lsp_types::{self, Position};

    fn edit(line: u32, from: u32, to: u32, text: &str) -> TextEdit {
        TextEdit::new(
            lsp_types::Range::new(Position::new(line, from), Position::new(line, to)),
            text.to_string(),
        )
    }

    #[test]
    fn edits_of_one_file_are_grouped_in_order() {
        let files = vec![
            (PathBuf::from("/p/a.rs"), vec![edit(0, 0, 0, "1")]),
            (PathBuf::from("/p/b.rs"), vec![edit(0, 0, 0, "2")]),
            (PathBuf::from("/p/a.rs"), vec![edit(0, 0, 0, "3")]),
        ];
        let grouped = group_by_file(files);
        let summary: Vec<(&str, Vec<&str>)> = grouped
            .iter()
            .map(|(path, batches)| {
                let texts = batches.iter().map(|b| b[0].new_text.as_str()).collect();
                (path.to_str().unwrap(), texts)
            })
            .collect();
        assert_eq!(
            summary,
            vec![("/p/a.rs", vec!["1", "3"]), ("/p/b.rs", vec!["2"])]
        );
    }

    #[test]
    fn summary_counts_files_and_lists_failures() {
        assert_eq!(summary(1, &[]), "Renamed in 1 file");
        let written = vec![
            (PathBuf::from("/p/a.rs"), Ok(())),
            (
                PathBuf::from("/p/b.rs"),
                Err(io::Error::new(io::ErrorKind::PermissionDenied, "denied")),
            ),
        ];
        assert_eq!(
            summary(3, &written),
            "Renamed in 3 files; not written: b.rs: denied"
        );
    }
}
