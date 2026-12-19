//! The disk part of a workspace edit: files edited, created, renamed and moved to the Trash, in the
//! server's order, with the file events for the server.

use std::path::Path;

use flux_lsp::edit::FileChange;
use flux_lsp::lsp_types::{FileChangeType, FileEvent};
use flux_lsp::position;

use crate::editor::rename;

/// The disk part of a workspace edit, in order; stops at the first failure (`failureHandling:
/// abort`). The file events for the server, and the result.
pub(in crate::editor) fn apply_on_disk(
    changes: Vec<FileChange>,
) -> (Vec<FileEvent>, Result<(), String>) {
    let mut events = Vec::new();
    let event = |path: &Path, typ| FileEvent {
        uri: position::uri_from_path(path),
        typ,
    };
    for change in changes {
        let result = match &change {
            FileChange::Edit { path, edits } => {
                rename::apply_to_file(path, std::slice::from_ref(edits))
                    .map(|()| events.push(event(path, FileChangeType::CHANGED)))
                    .map_err(|error| format!("{}: {error}", path.display()))
            }
            FileChange::Create {
                path,
                overwrite,
                ignore_if_exists,
            } => {
                if path.exists() && !overwrite {
                    if *ignore_if_exists {
                        Ok(())
                    } else {
                        Err(format!("{} already exists", path.display()))
                    }
                } else {
                    path.parent()
                        .map_or(Ok(()), std::fs::create_dir_all)
                        .and_then(|()| std::fs::write(path, ""))
                        .map(|()| events.push(event(path, FileChangeType::CREATED)))
                        .map_err(|error| format!("{}: {error}", path.display()))
                }
            }
            FileChange::Rename {
                from,
                to,
                overwrite,
                ignore_if_exists,
            } => {
                if to.exists() && !overwrite {
                    if *ignore_if_exists {
                        Ok(())
                    } else {
                        Err(format!("{} already exists", to.display()))
                    }
                } else {
                    to.parent()
                        .map_or(Ok(()), std::fs::create_dir_all)
                        .and_then(|()| std::fs::rename(from, to))
                        .map(|()| {
                            events.push(event(from, FileChangeType::DELETED));
                            events.push(event(to, FileChangeType::CREATED));
                        })
                        .map_err(|error| format!("{}: {error}", from.display()))
                }
            }
            FileChange::Delete {
                path,
                recursive,
                ignore_if_not_exists,
            } => {
                if !path.exists() {
                    if *ignore_if_not_exists {
                        Ok(())
                    } else {
                        Err(format!("{} doesn't exist", path.display()))
                    }
                } else {
                    // To the Trash, as the tree deletes: a refactoring can be undone by hand.
                    trash(path, *recursive)
                        .map(|()| events.push(event(path, FileChangeType::DELETED)))
                        .map_err(|error| format!("{}: {error}", path.display()))
                }
            }
        };
        if let Err(error) = result {
            return (events, Err(error));
        }
    }
    (events, Ok(()))
}

/// Moves a file (or, `recursive`, a folder) to the Trash.
fn trash(path: &Path, recursive: bool) -> std::io::Result<()> {
    if path.is_dir() && !recursive && std::fs::read_dir(path)?.next().is_some() {
        return Err(std::io::Error::other("the folder isn't empty"));
    }
    flux_fs::ops::trash(&[path.to_path_buf()])
}

#[cfg(test)]
mod tests {
    use super::*;
    use flux_lsp::lsp_types;

    #[test]
    fn disk_steps_run_in_order_and_stop_at_a_failure() {
        let dir = std::env::temp_dir().join(format!("flux-code-actions-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let new = dir.join("sub/new.rs");
        let edit = |text: &str| lsp_types::TextEdit {
            range: lsp_types::Range::default(),
            new_text: text.into(),
        };
        let (events, result) = apply_on_disk(vec![
            FileChange::Create {
                path: new.clone(),
                overwrite: false,
                ignore_if_exists: false,
            },
            FileChange::Edit {
                path: new.clone(),
                edits: vec![edit("fn moved() {}\n")],
            },
            FileChange::Rename {
                from: new.clone(),
                to: dir.join("moved.rs"),
                overwrite: false,
                ignore_if_exists: false,
            },
        ]);
        assert_eq!(result, Ok(()));
        assert_eq!(events.len(), 4);
        assert_eq!(
            std::fs::read_to_string(dir.join("moved.rs")).unwrap(),
            "fn moved() {}\n"
        );
        // An existing file isn't created over: the steps after it don't run.
        let (_, result) = apply_on_disk(vec![
            FileChange::Create {
                path: dir.join("moved.rs"),
                overwrite: false,
                ignore_if_exists: false,
            },
            FileChange::Edit {
                path: dir.join("moved.rs"),
                edits: vec![edit("// no\n")],
            },
        ]);
        assert!(result.is_err());
        assert_eq!(
            std::fs::read_to_string(dir.join("moved.rs")).unwrap(),
            "fn moved() {}\n"
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
