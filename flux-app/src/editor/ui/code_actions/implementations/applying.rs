//! Applying an action: resolving it, running its command, its edits in texts and on disk.

use std::path::{Path, PathBuf};

use flux_lsp::edit::FileChange;
use flux_lsp::lsp_types::notification::DidChangeWatchedFiles;
use flux_lsp::lsp_types::request::{CodeActionResolveRequest, ExecuteCommand};
use flux_lsp::lsp_types::{
    self, CodeAction, CodeActionOrCommand, Command, DidChangeWatchedFilesParams,
    ExecuteCommandParams, WorkspaceEdit,
};
use flux_lsp::{ApplyEdit, LanguageServer};
use gpui::prelude::*;
use gpui::{Context, Entity, Task, WeakEntity};

use crate::base::notification_center::NotificationGroup;
use crate::base::notifications::Notification;
use crate::editor::Editor;
use crate::editor::model::code_actions::resolves_code_actions;
use crate::editor::navigation::canonical;
use crate::editor::services::code_actions::apply_on_disk;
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
