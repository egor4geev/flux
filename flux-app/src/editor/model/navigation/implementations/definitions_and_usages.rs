//! Going to a definition and finding usages.

use std::path::Path;

use flux_lsp::lsp_types::request::{GotoDefinition, References};
use flux_lsp::lsp_types::{GotoDefinitionParams, ReferenceContext, ReferenceParams};
use flux_lsp::position;
use gpui::prelude::*;
use gpui::{App, AsyncWindowContext, Context, WeakEntity, Window};

use crate::editor::locations::{self, ListKind, NavTarget};
use crate::editor::model::navigation::{
    FindUsages, GoToDefinition, Request, canonical, current_place, jump, report, symbol_at,
};
use crate::i18n::tr;
use crate::workspace::Workspace;

// --- Go to definition and find usages ---

pub(in crate::editor::model::navigation) fn go_to_definition(
    workspace: &mut Workspace,
    _: &GoToDefinition,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let Some(request) = Request::active(workspace, cx) else {
        return;
    };
    let params = GotoDefinitionParams {
        text_document_position_params: request.position_params(),
        work_done_progress_params: Default::default(),
        partial_result_params: Default::default(),
    };
    let response = request.server.request::<GotoDefinition>(params);
    let task = cx.spawn_in(window, async move |this, cx| {
        let result = response.await;
        let targets = match result {
            Ok(response) => locations::from_definition(response),
            Err(error) => {
                this.update(cx, |this, cx| {
                    report(
                        this,
                        "Go to definition failed: {0}",
                        &error,
                        &request.server,
                        cx,
                    )
                })
                .ok();
                return;
            }
        };
        let on_itself = this
            .update(cx, |this, cx| {
                targets.len() == 1 && is_at_cursor(this, &request, &targets[0], cx)
            })
            .unwrap_or(false);
        // On the definition itself, cmd-b shows its usages, as in JetBrains IDEs.
        if on_itself {
            return usages(this, request, cx).await;
        }
        match targets.len() {
            0 => {
                this.update(cx, |this, cx| {
                    this.show_message(tr("No definition found").into(), cx)
                })
                .ok();
            }
            1 => {
                let target = targets.into_iter().next().expect("one target");
                this.update_in(cx, |this, window, cx| {
                    let origin = current_place(this, cx);
                    jump(this, target, origin, window, cx);
                })
                .ok();
            }
            _ => show_list(this, ListKind::Definitions, targets, cx).await,
        }
    });
    workspace.navigation.pending = Some(task);
}

/// The target is where the cursor already is: the same file, the cursor within its range.
fn is_at_cursor(workspace: &Workspace, request: &Request, target: &NavTarget, cx: &App) -> bool {
    let editor = request.editor.read(cx);
    let same_file = editor
        .document
        .path()
        .is_some_and(|path| canonical(path) == canonical(&target.path));
    if !same_file || workspace.active_editor().as_ref() != Some(&request.editor) {
        return false;
    }
    let range = position::range_from_lsp(editor.document.text(), target.range);
    range.contains(&request.cursor) || range.end == request.cursor
}

pub(in crate::editor::model::navigation) fn find_usages(
    workspace: &mut Workspace,
    _: &FindUsages,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let Some(request) = Request::active(workspace, cx) else {
        return;
    };
    let task = cx.spawn_in(window, async move |this, cx| {
        usages(this, request, cx).await
    });
    workspace.navigation.pending = Some(task);
}

/// Asks for the usages of the symbol at the cursor and shows them in a list.
pub(in crate::editor::model::navigation) async fn usages(
    this: WeakEntity<Workspace>,
    request: Request,
    cx: &mut AsyncWindowContext,
) {
    let params = ReferenceParams {
        text_document_position: request.position_params(),
        work_done_progress_params: Default::default(),
        partial_result_params: Default::default(),
        context: ReferenceContext {
            include_declaration: true,
        },
    };
    let symbol = cx
        .update(|_, cx| symbol_at(request.editor.read(cx), request.cursor))
        .ok()
        .flatten();
    let result = request.server.request::<References>(params).await;
    let targets = match result {
        Ok(locations) => locations::from_locations(locations.unwrap_or_default()),
        Err(error) => {
            this.update(cx, |this, cx| {
                report(this, "Find usages failed: {0}", &error, &request.server, cx)
            })
            .ok();
            return;
        }
    };
    if targets.is_empty() {
        this.update(cx, |this, cx| {
            this.show_message(tr("No usages found").into(), cx)
        })
        .ok();
        return;
    }
    show_list(this, ListKind::Usages { symbol }, targets, cx).await;
}

/// Reads the lines of the places in the background (open documents as they are in the editor,
/// other files from disk), then shows the list.
async fn show_list(
    this: WeakEntity<Workspace>,
    kind: ListKind,
    targets: Vec<NavTarget>,
    cx: &mut AsyncWindowContext,
) {
    let Ok((texts, root, origin)) = this.update(cx, |this, cx| {
        let texts = this
            .editors(cx)
            .iter()
            .filter_map(|editor| {
                let document = &editor.read(cx).document;
                Some((canonical(document.path()?), document.text().clone()))
            })
            .collect();
        let root = this.root().map(Path::to_path_buf);
        (texts, root, current_place(this, cx))
    }) else {
        return;
    };
    let first = origin.as_ref().map(|place| canonical(&place.path));
    let rows = cx
        .background_spawn(async move {
            locations::rows(targets, &texts, root.as_deref(), first.as_deref())
        })
        .await;
    this.update_in(cx, |this, window, cx| {
        locations::open(this, kind, rows, origin, window, cx)
    })
    .ok();
}
