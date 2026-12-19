//! Navigation actions, jumps and the list of definitions or usages. The keys of navigation, and a click with ⌘.
//!
//! Keys follow the JetBrains macOS keymap: cmd-b on a definition itself shows its usages, as
//! there.

use std::path::Path;

use flux_lsp::lsp_types::request::{
    Formatting, GotoDefinition, PrepareRenameRequest, RangeFormatting, References,
};
use flux_lsp::lsp_types::{
    DocumentFormattingParams, DocumentRangeFormattingParams, FormattingOptions,
    GotoDefinitionParams, OneOf, PrepareRenameResponse, ReferenceContext, ReferenceParams,
    RenameOptions,
};
use flux_lsp::position;
use futures::future::Either;
use gpui::prelude::*;
use gpui::{
    App, AsyncWindowContext, Context, Div, KeyBinding, MouseDownEvent, WeakEntity, Window, actions,
};

use crate::base::theme;
use crate::editor::locations::{self, ListKind, NavTarget};
use crate::editor::model::navigation::{
    Place, Request, apply_formatting, current_place, is_at_cursor, report, supported, symbol_at,
    word_at,
};
use crate::editor::services::navigation::canonical;
use crate::editor::{Editor, rename};
use crate::i18n::tr;
use crate::workspace::Workspace;

actions!(
    navigation,
    [
        GoToDefinition,
        FindUsages,
        ReformatCode,
        RenameSymbol,
        NavigateBack,
        NavigateForward,
    ]
);

pub fn init(cx: &mut App) {
    let editor = Some("Editor");
    let workspace = Some("Workspace");
    crate::base::keymap::bind_keys(
        cx,
        [
            KeyBinding::new("cmd-b", GoToDefinition, editor),
            KeyBinding::new("alt-f7", FindUsages, editor),
            KeyBinding::new("cmd-alt-l", ReformatCode, editor),
            KeyBinding::new("shift-f6", RenameSymbol, editor),
            KeyBinding::new("cmd-[", NavigateBack, workspace),
            KeyBinding::new("cmd-]", NavigateForward, workspace),
            KeyBinding::new("cmd-alt-left", NavigateBack, workspace),
            KeyBinding::new("cmd-alt-right", NavigateForward, workspace),
        ],
    );
    rename::init(cx);
}

/// Registers the workspace actions of this module.
pub fn actions(root: Div, cx: &mut Context<Workspace>) -> Div {
    root.on_action(cx.listener(go_to_definition))
        .on_action(cx.listener(find_usages))
        .on_action(cx.listener(reformat))
        .on_action(cx.listener(rename_symbol))
        .on_action(cx.listener(|this, _: &NavigateBack, window, cx| {
            let current = current_place(this, cx);
            if let Some(place) = this.navigation.back(current) {
                go_to_place(this, place, window, cx);
            }
        }))
        .on_action(cx.listener(|this, _: &NavigateForward, window, cx| {
            let current = current_place(this, cx);
            if let Some(place) = this.navigation.forward(current) {
                go_to_place(this, place, window, cx);
            }
        }))
}

/// From `Editor::on_mouse_down`: cmd-click on a plugin's link goes to its plugin, on a word — to
/// its definition. `true` if handled.
pub fn cmd_click(
    editor: &mut Editor,
    event: &MouseDownEvent,
    window: &mut Window,
    cx: &mut Context<Editor>,
) -> bool {
    let modifiers = event.modifiers;
    if !crate::base::keymap::secondary_alone(crate::base::keymap::KeyOs::current(), &modifiers)
        || event.click_count != 1
    {
        return false;
    }
    let text = editor.document.text();
    let Some(position) = editor
        .layout
        .as_ref()
        .map(|layout| layout.position_for_point(text, event.position))
    else {
        return false;
    };
    // A plugin's link (part 10.3, `TRACK-142`) goes to its plugin.
    if let Some((_, link)) = crate::editor::hover::plugin_link_at(editor, position) {
        let store = editor
            .plugins
            .as_ref()
            .map(|store| store.entity_id())
            .or_else(|| crate::base::links::store_of(window, cx));
        crate::base::links::activate(&link, store, cx);
        return true;
    }
    // Away from words (spaces, punctuation, past the end of a line) it is an ordinary click.
    let Some(word) = word_at(text, position) else {
        return false;
    };
    // Right after the last letter counts as on the word; the request goes from inside it.
    let position = position.min(word.end - 1);
    editor.click_caret(position, cx);
    window.dispatch_action(Box::new(GoToDefinition), cx);
    true
}

/// Opens a place from the history, cursor at its position.
fn go_to_place(
    workspace: &mut Workspace,
    place: Place,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    workspace.open_and(place.path, true, window, cx, move |workspace, cx| {
        if let Some(editor) = workspace.active_editor() {
            editor.update(cx, |editor, cx| {
                let position = place.position.min(editor.document.text().len_chars());
                editor.select_range(position..position, cx);
            });
        }
    });
}

/// Jumps to a place the server named (`Back` returns to `origin`): opens the file, cursor at the
/// start of the range, the line in view.
pub(crate) fn jump(
    workspace: &mut Workspace,
    target: NavTarget,
    origin: Option<Place>,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    if let Some(origin) = origin {
        workspace.navigation.record(origin);
    }
    let range = target.range;
    workspace.open_and(target.path, true, window, cx, move |workspace, cx| {
        if let Some(editor) = workspace.active_editor() {
            editor.update(cx, |editor, cx| {
                let start = position::from_lsp(editor.document.text(), range.start);
                editor.select_range(start..start, cx);
            });
        }
    });
}

// --- Go to definition and find usages ---

fn go_to_definition(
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

fn find_usages(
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
async fn usages(this: WeakEntity<Workspace>, request: Request, cx: &mut AsyncWindowContext) {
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

// --- Reformat ---

fn reformat(
    workspace: &mut Workspace,
    _: &ReformatCode,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let Some(mut request) = Request::active(workspace, cx) else {
        return;
    };
    // Formatting may be another server's job (Python: ruff next to pyright).
    if let Some((server, uri)) =
        crate::editor::lsp::document_server_with(request.editor.read(cx), |caps| {
            supported(&caps.document_formatting_provider)
                || supported(&caps.document_range_formatting_provider)
        })
    {
        request.server = server;
        request.uri = uri;
    }
    let options = FormattingOptions {
        tab_size: theme::TAB_WIDTH as u32,
        insert_spaces: true,
        ..Default::default()
    };
    let (selection, version) = {
        let editor = request.editor.read(cx);
        let primary = editor.document.selection().primary();
        let selection = (!primary.is_empty())
            .then(|| position::range_to_lsp(editor.document.text(), primary.from()..primary.to()));
        (selection, crate::editor::lsp::document_version(editor))
    };
    let can_format_range = request
        .server
        .capabilities()
        .is_some_and(|capabilities| supported(&capabilities.document_range_formatting_provider));
    // With a selection, only the selection is formatted, if the server can do that.
    let response = match selection {
        Some(range) if can_format_range => Either::Left(request.server.request::<RangeFormatting>(
            DocumentRangeFormattingParams {
                text_document: request.document(),
                range,
                options,
                work_done_progress_params: Default::default(),
            },
        )),
        _ => Either::Right(
            request
                .server
                .request::<Formatting>(DocumentFormattingParams {
                    text_document: request.document(),
                    options,
                    work_done_progress_params: Default::default(),
                }),
        ),
    };
    let task = cx.spawn_in(window, async move |this, cx| {
        let result = response.await;
        this.update(cx, |this, cx| match result {
            Ok(edits) => request.editor.update(cx, |editor, cx| {
                // The edits are for the text the request was made for.
                if crate::editor::lsp::document_version(editor) != version {
                    let message = tr("The file changed while reformatting — try again");
                    return editor.show_status(message.into(), cx);
                }
                let message = if apply_formatting(editor, &edits.unwrap_or_default(), cx) {
                    tr("Reformatted")
                } else {
                    tr("Already formatted")
                };
                editor.show_status(message.into(), cx);
            }),
            Err(error) => report(this, "Reformat failed: {0}", &error, &request.server, cx),
        })
        .ok();
    });
    workspace.navigation.pending = Some(task);
}

// --- Rename ---

/// Renaming a symbol.
fn rename_symbol(
    workspace: &mut Workspace,
    _: &RenameSymbol,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let Some(request) = Request::active(workspace, cx) else {
        return;
    };
    let prepare = request.server.capabilities().is_some_and(|capabilities| {
        matches!(
            capabilities.rename_provider,
            Some(OneOf::Right(RenameOptions {
                prepare_provider: Some(true),
                ..
            }))
        )
    });
    if !prepare {
        return rename::open(workspace, request, None, None, window, cx);
    }
    // The server says what can be renamed and where its name is.
    let response = request
        .server
        .request::<PrepareRenameRequest>(request.position_params());
    let task = cx.spawn_in(window, async move |this, cx| {
        let result = response.await;
        this.update_in(cx, |this, window, cx| match result {
            Ok(Some(PrepareRenameResponse::Range(range))) => {
                rename::open(this, request, Some(range), None, window, cx)
            }
            Ok(Some(PrepareRenameResponse::RangeWithPlaceholder { range, placeholder })) => {
                rename::open(this, request, Some(range), Some(placeholder), window, cx)
            }
            Ok(Some(PrepareRenameResponse::DefaultBehavior { .. })) => {
                rename::open(this, request, None, None, window, cx)
            }
            Ok(None) => this.show_message(tr("This symbol can't be renamed").into(), cx),
            Err(error) => report(this, "Can't rename: {0}", &error, &request.server, cx),
        })
        .ok();
    });
    workspace.navigation.pending = Some(task);
}
