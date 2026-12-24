//! Window-level LSP code actions, server `workspace/applyEdit`, and multi-file rename edits.

use std::path::{Path, PathBuf};
use std::rc::Rc;

use flux_lsp::edit::FileChange;
use flux_lsp::lsp_types::notification::DidChangeWatchedFiles;
use flux_lsp::lsp_types::request::{CodeActionResolveRequest, ExecuteCommand};
use flux_lsp::lsp_types::{
    self, CodeAction, CodeActionOrCommand, Command, DidChangeWatchedFilesParams,
    ExecuteCommandParams, FileChangeType, FileEvent, WorkspaceEdit,
};
use flux_lsp::{ApplyEdit, LanguageServer, position};
use gpui::prelude::*;
use gpui::{App, Context, Div, Entity, SharedString, Task, WeakEntity, Window};

use super::Workspace;
use crate::base::notification_center::NotificationGroup;
use crate::base::notifications::Notification;
use crate::editor::Editor;
use crate::editor::actions::RunServerFix;
use crate::editor::code_actions::{
    ContextActions, ShowContextActions, apply_on_disk, build_popup, resolves_code_actions,
};
use crate::editor::navigation::{Request, canonical};
use crate::editor::popup::{FIELD_TEXT_INSET, FORM_HEIGHT};
use crate::editor::rename::{
    RenameField, apply_to_file, document_edits, group_by_file, prepare_target, summary,
};
use crate::i18n::{tr, trf};

/// The window's handlers: ⌥↵ from a focused editor, a fix picked in the hover.
pub(super) fn code_action_handlers(root: Div, cx: &mut Context<Workspace>) -> Div {
    root.on_action(
        cx.listener(|workspace, _: &ShowContextActions, window, cx| show(workspace, window, cx)),
    )
    .on_action(cx.listener(|workspace, RunServerFix(fix), _, cx| {
        run_action(workspace, fix.server.clone(), fix.item.clone(), cx)
    }))
}

/// ⌥↵: asks the servers of the focused document and shows the popup at the caret.
fn show(workspace: &mut Workspace, window: &mut Window, cx: &mut Context<Workspace>) {
    let editor = workspace
        .editors(cx)
        .into_iter()
        .find(|editor| editor.read(cx).is_focused(window))
        .or_else(|| workspace.active_editor());
    let Some(editor) = editor else {
        return;
    };
    if editor.read(cx).is_read_only() {
        return;
    }
    let lsp = workspace.lsp.clone();
    let anchor = Workspace::caret_point(workspace, window, cx);
    let weak = cx.entity().downgrade();
    let on_run = Rc::new({
        let weak = weak.clone();
        move |server, item, cx: &mut App| {
            weak.update(cx, |workspace, cx| run_action(workspace, server, item, cx))
                .ok();
        }
    });
    let on_message = Rc::new(move |message: SharedString, cx: &mut App| {
        weak.update(cx, |workspace, cx| workspace.show_message(message, cx))
            .ok();
    });
    workspace.toggle_modal::<ContextActions>(window, cx, move |window, cx| {
        build_popup(&editor, &lsp, on_run, on_message, window, cx)
    });
    if let Some(anchor) = anchor {
        workspace.anchor_modal(anchor);
    }
}

/// Opens the rename field for the symbol at the cursor.
pub(super) fn open_rename(
    workspace: &mut Workspace,
    request: Request,
    range: Option<lsp_types::Range>,
    placeholder: Option<String>,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let Some((name, anchor)) = prepare_target(&request, range, placeholder, cx) else {
        return workspace.show_message(tr("Place the cursor on a symbol to rename it").into(), cx);
    };
    let weak = cx.entity().downgrade();
    let on_apply = Rc::new(
        move |edit: &WorkspaceEdit, server: LanguageServer, window: &mut Window, cx: &mut App| {
            weak.update(cx, |workspace, cx| {
                apply_rename_edit(workspace, edit, server, window, cx)
            })
            .unwrap_or(Ok(()))
        },
    );
    workspace.toggle_modal(window, cx, move |window, cx| {
        RenameField::new(request, name, on_apply, window, cx)
    });
    workspace.anchor_modal_at_text(anchor, FIELD_TEXT_INSET, FORM_HEIGHT, window);
}

/// Applies a rename workspace edit: open documents through their editors (one undo step each),
/// other files on disk in the background; the status bar reports the result.
fn apply_rename_edit(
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
            let path = canonical(editor.read(cx).document().path()?);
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
                    let document = editor.document();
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
        if !changed.is_empty() {
            server
                .notify::<DidChangeWatchedFiles>(DidChangeWatchedFilesParams { changes: changed });
        }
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

/// Runs a chosen code action or command of `server`: resolve, edit, command.
fn run_action(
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
pub(super) fn apply_server_edit(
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
/// each), everything else — files on disk, created, renamed, deleted — in the background.
fn apply_edit(
    workspace: &mut Workspace,
    edit: &WorkspaceEdit,
    server: LanguageServer,
    cx: &mut Context<Workspace>,
) -> Task<Result<(), String>> {
    let changes = match flux_lsp::edit::workspace_changes(edit) {
        Ok(changes) => changes,
        Err(error) => return Task::ready(Err(error)),
    };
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
            let path = canonical(editor.read(cx).document().path()?);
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
            let document = editor.document();
            let changes = document_edits(document.text(), &batches, document.line_ending());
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
