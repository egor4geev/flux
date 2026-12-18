//! Applying an action: resolving it, running its command, its edits in texts and on disk.

use std::path::{Path, PathBuf};

use flux_lsp::edit::FileChange;
use flux_lsp::lsp_types::notification::DidChangeWatchedFiles;
use flux_lsp::lsp_types::request::{CodeActionResolveRequest, ExecuteCommand};
use flux_lsp::lsp_types::{
    self, CodeAction, CodeActionOrCommand, Command, DidChangeWatchedFilesParams,
    ExecuteCommandParams, FileChangeType, FileEvent, WorkspaceEdit,
};
use flux_lsp::{ApplyEdit, LanguageServer, position};
use gpui::prelude::*;
use gpui::{Context, Entity, Task, WeakEntity};

use crate::base::notification_center::NotificationGroup;
use crate::base::notifications::Notification;
use crate::editor::Editor;
use crate::editor::navigation::canonical;
use crate::editor::ui::code_actions::resolves_code_actions;
use crate::editor::ui::rename;
use crate::i18n::{tr, trf};
use crate::workspace::Workspace;

// --- Applying ---

/// Runs a chosen code action or command of `server`: resolve, edit, command.
pub(in crate::editor::ui::code_actions) fn run_action(
    _workspace: &mut Workspace,
    server: LanguageServer,
    item: CodeActionOrCommand,
    cx: &mut Context<Workspace>,
) {
    cx.spawn(async move |this, cx| {
        let action = match item {
            CodeActionOrCommand::Command(command) => {
                execute(&server, command, &this, cx).await;
                return;
            }
            CodeActionOrCommand::CodeAction(action) => action,
        };
        let action = resolve(&server, action).await;
        if let Some(edit) = action.edit.as_ref() {
            let applied = this.update(cx, |workspace, cx| {
                apply_edit(workspace, edit, server.clone(), cx)
            });
            let Ok(applied) = applied else {
                return;
            };
            if let Err(error) = applied.await {
                report(
                    &this,
                    trf("Couldn't apply “{0}”: {1}", &[&action.title, &error]),
                    cx,
                );
                return;
            }
        }
        if let Some(command) = action.command {
            execute(&server, command, &this, cx).await;
        }
    })
    .detach();
}

/// The action with its edit, when the server leaves it for `codeAction/resolve`.
async fn resolve(server: &LanguageServer, action: CodeAction) -> CodeAction {
    let resolvable = action.edit.is_none()
        && action.data.is_some()
        && server
            .capabilities()
            .is_some_and(|capabilities| resolves_code_actions(&capabilities));
    if !resolvable {
        return action;
    }
    match server
        .request::<CodeActionResolveRequest>(action.clone())
        .await
    {
        Ok(resolved) => resolved,
        Err(error) => {
            eprintln!("flux: codeAction/resolve of {}: {error}", server.name());
            action
        }
    }
}

/// `workspace/executeCommand`, when the server knows the command (client-side commands of a
/// server's own editor plugin — "trigger parameter hints" — are skipped).
async fn execute(
    server: &LanguageServer,
    command: Command,
    workspace: &WeakEntity<Workspace>,
    cx: &mut gpui::AsyncApp,
) {
    let known = server.capabilities().is_some_and(|capabilities| {
        capabilities
            .execute_command_provider
            .as_ref()
            .is_some_and(|provider| provider.commands.contains(&command.command))
    });
    if !known {
        return;
    }
    let title = command.title.clone();
    let result = server
        .request::<ExecuteCommand>(ExecuteCommandParams {
            command: command.command,
            arguments: command.arguments.unwrap_or_default(),
            work_done_progress_params: Default::default(),
        })
        .await;
    if let Err(error) = result
        && !error.is_outdated()
    {
        report(workspace, trf("“{0}” failed: {1}", &[&title, &error]), cx);
    }
}

fn report(workspace: &WeakEntity<Workspace>, message: String, cx: &mut gpui::AsyncApp) {
    workspace
        .update(cx, |workspace, cx| {
            workspace.show_message(message.into(), cx)
        })
        .ok();
}

/// A server's `workspace/applyEdit` (while it runs a command): applied like a code action's edit,
/// then answered.
pub(crate) fn apply_server_edit(
    workspace: &mut Workspace,
    server: LanguageServer,
    request: ApplyEdit,
    cx: &mut Context<Workspace>,
) {
    let applied = apply_edit(workspace, &request.params.edit, server, cx);
    cx.spawn(async move |_, _| match applied.await {
        Ok(()) => request.respond(true, None),
        Err(error) => request.respond(false, Some(error)),
    })
    .detach();
}

/// Applies a workspace edit: documents open in editors through their editors (one undo step
/// each), everything else — files on disk, created, renamed, deleted — in the background, in the
/// server's order; the server learns which files changed on disk. `Err` — why not everything was
/// applied (the open documents may already have their edits).
pub(crate) fn apply_edit(
    workspace: &mut Workspace,
    edit: &WorkspaceEdit,
    server: LanguageServer,
    cx: &mut Context<Workspace>,
) -> Task<Result<(), String>> {
    let changes = match flux_lsp::edit::workspace_changes(edit) {
        Ok(changes) => changes,
        Err(error) => return Task::ready(Err(error)),
    };
    // Files a file operation touches are left to the disk, after it.
    let operated: Vec<PathBuf> = changes
        .iter()
        .flat_map(|change| match change {
            FileChange::Edit { .. } => vec![],
            FileChange::Create { path, .. } | FileChange::Delete { path, .. } => {
                vec![canonical(path)]
            }
            FileChange::Rename { from, to, .. } => vec![canonical(from), canonical(to)],
        })
        .collect();
    let editors: Vec<(PathBuf, Entity<Editor>)> = workspace
        .editors(cx)
        .into_iter()
        .filter_map(|editor| {
            let path = canonical(editor.read(cx).document.path()?);
            Some((path, editor))
        })
        .collect();
    let open = |path: &Path| {
        let key = canonical(path);
        if operated.contains(&key) {
            return None;
        }
        editors
            .iter()
            .find(|(open, _)| *open == key)
            .map(|(_, editor)| editor.clone())
    };
    // Edits of open documents, by file in order: one undo step each.
    let mut in_editors: Vec<(Entity<Editor>, Vec<Vec<lsp_types::TextEdit>>)> = Vec::new();
    let mut on_disk: Vec<FileChange> = Vec::new();
    for change in changes {
        match change {
            FileChange::Edit { path, edits } => match open(&path) {
                Some(editor) => match in_editors.iter_mut().find(|(known, _)| *known == editor) {
                    Some((_, batches)) => batches.push(edits),
                    None => in_editors.push((editor, vec![edits])),
                },
                None => on_disk.push(FileChange::Edit { path, edits }),
            },
            operation => on_disk.push(operation),
        }
    }
    for (editor, batches) in in_editors {
        editor.update(cx, |editor, cx| {
            let document = &editor.document;
            let changes = rename::document_edits(document.text(), &batches, document.line_ending());
            if !changes.is_empty() {
                editor.replace_ranges(changes, cx);
            }
        });
    }
    if on_disk.is_empty() {
        return Task::ready(Ok(()));
    }
    let moves: Vec<(PathBuf, PathBuf)> = on_disk
        .iter()
        .filter_map(|change| match change {
            FileChange::Rename { from, to, .. } => Some((from.clone(), to.clone())),
            _ => None,
        })
        .collect();
    let written = cx.background_spawn(async move { apply_on_disk(on_disk) });
    cx.spawn(async move |this, cx| {
        let (events, result) = written.await;
        if !events.is_empty() {
            server.notify::<DidChangeWatchedFiles>(DidChangeWatchedFilesParams { changes: events });
        }
        this.update(cx, |workspace, cx| {
            // Open documents moved with their files.
            for (from, to) in &moves {
                workspace.documents_moved(from, to, cx);
            }
            if let Err(error) = &result {
                let notification = Notification::warning(tr("Couldn't apply the edit"))
                    .body(error.clone())
                    .group(NotificationGroup::LanguageServers);
                workspace.notify(notification, cx);
            }
        })
        .ok();
        result
    })
}

/// The disk part of a workspace edit, in order; stops at the first failure (`failureHandling:
/// abort`). The file events for the server, and the result.
fn apply_on_disk(changes: Vec<FileChange>) -> (Vec<FileEvent>, Result<(), String>) {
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
