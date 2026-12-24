//! Window-level LSP navigation: go to definition, find usages, reformat, rename entry, jump
//! history, and the location picker modal.

use std::path::Path;
use std::rc::Rc;
use std::time::Duration;

use flux_lsp::lsp_types::request::{
    Formatting, GotoDefinition, PrepareRenameRequest, RangeFormatting, References,
};
use flux_lsp::lsp_types::{
    DocumentFormattingParams, DocumentRangeFormattingParams, FormattingOptions,
    GotoDefinitionParams, OneOf, PrepareRenameResponse, ReferenceContext, ReferenceParams,
    RenameOptions,
};
use flux_lsp::{LanguageServer, RequestError, position};
use futures::future::{Either, select};
use gpui::prelude::*;
use gpui::{AsyncWindowContext, Context, Div, WeakEntity, Window};

use super::Workspace;
use super::lsp_edits;
use crate::base::notification_center::NotificationGroup;
use crate::base::notifications::Notification;
use crate::base::theme;
use crate::editor::locations::{self, ListKind, LocationRow, NavTarget};
use crate::editor::navigation::{
    FindUsages, GoToDefinition, NavigateBack, NavigateForward, Place, ReformatCode, RenameSymbol,
    Request, apply_formatting, canonical, classify_error, current_place, is_at_cursor, supported,
    symbol_at,
};
use crate::editor::usages::{CARD_HEIGHT, UsagesCard};
use crate::i18n::tr;

/// How far the card of places starts to the left of the caret.
const CARD_INSET: f32 = 8.;

/// A server that hasn't named the usages by then is waited for in the card.
const LOADING_DELAY: Duration = Duration::from_millis(250);

/// Registers the window-level navigation and refactoring actions.
pub(super) fn actions(root: Div, cx: &mut Context<Workspace>) -> Div {
    root.on_action(cx.listener(go_to_definition))
        .on_action(cx.listener(find_usages))
        .on_action(cx.listener(reformat))
        .on_action(cx.listener(rename_symbol))
        .on_action(cx.listener(|this, _: &NavigateBack, window, cx| {
            let current = active_place(this, cx);
            if let Some(place) = this.navigation.back(current) {
                go_to_place(this, place, window, cx);
            }
        }))
        .on_action(cx.listener(|this, _: &NavigateForward, window, cx| {
            let current = active_place(this, cx);
            if let Some(place) = this.navigation.forward(current) {
                go_to_place(this, place, window, cx);
            }
        }))
}

impl Workspace {
    /// Whether Back and Forward lead somewhere.
    pub(crate) fn navigation_ways(&self) -> (bool, bool) {
        self.navigation.ways()
    }
}

fn active_place(workspace: &Workspace, cx: &gpui::App) -> Option<Place> {
    let editor = workspace.active_editor()?;
    current_place(&editor, cx)
}

fn active_request(workspace: &mut Workspace, cx: &mut Context<Workspace>) -> Option<Request> {
    let editor = workspace.active_editor()?;
    match Request::from_editor(editor, workspace.lsp.read(cx), cx) {
        Ok(request) => Some(request),
        Err(message) => {
            workspace.show_message(message.into(), cx);
            None
        }
    }
}

fn report(
    workspace: &mut Workspace,
    template: &str,
    error: &RequestError,
    server: &LanguageServer,
    cx: &mut Context<Workspace>,
) {
    let Some((message, failed)) = classify_error(template, error, server) else {
        return;
    };
    if failed {
        let notification = Notification::error(message)
            .body(server.name().to_string())
            .group(NotificationGroup::LanguageServers);
        workspace.notify(notification, cx);
    } else {
        workspace.show_message(message.into(), cx);
    }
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
                let position = place.position.min(editor.document().text().len_chars());
                editor.select_range(position..position, cx);
            });
        }
    });
}

/// Jumps to a place the server named (`Back` returns to `origin`): opens the file, cursor at the
/// start of the range, the line in view.
fn jump(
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
                let start = position::from_lsp(editor.document().text(), range.start);
                editor.select_range(start..start, cx);
            });
        }
    });
}

/// Opens the card with the places at the caret (`rows: None` — the server hasn't answered yet);
/// Enter jumps to the chosen one.
fn open_locations(
    workspace: &mut Workspace,
    kind: ListKind,
    rows: Option<Vec<LocationRow>>,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let anchor = Workspace::caret_anchor(workspace, window, cx);
    let origin = active_place(workspace, cx);
    let weak = cx.entity().downgrade();
    let on_confirm = Rc::new(
        move |target, origin, window: &mut Window, cx: &mut gpui::App| {
            weak.update(cx, |workspace, cx| {
                jump(workspace, target, origin, window, cx)
            })
            .ok();
        },
    );
    workspace.toggle_modal(window, cx, move |window, cx| {
        UsagesCard::new(kind, rows, origin, on_confirm, window, cx)
    });
    workspace.anchor_modal_at_text(anchor, CARD_INSET, CARD_HEIGHT, window);
}

fn go_to_definition(
    workspace: &mut Workspace,
    _: &GoToDefinition,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let Some(request) = active_request(workspace, cx) else {
        return;
    };
    let params = GotoDefinitionParams {
        text_document_position_params: request.position_params(),
        work_done_progress_params: Default::default(),
        partial_result_params: Default::default(),
    };
    let response = request.server.request::<GotoDefinition>(params);
    let task = cx.spawn_in(window, async move |this, cx| {
        let targets = match response.await {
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
                let active = this.active_editor();
                targets.len() == 1 && is_at_cursor(active.as_ref(), &request, &targets[0], cx)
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
                    let origin = active_place(this, cx);
                    jump(this, target, origin, window, cx);
                })
                .ok();
            }
            _ => {
                let rows = rows_of(&this, targets, cx).await;
                this.update_in(cx, |this, window, cx| {
                    open_locations(this, ListKind::Definitions, Some(rows), window, cx)
                })
                .ok();
            }
        }
    });
    workspace.navigation.set_pending(task);
}

fn find_usages(
    workspace: &mut Workspace,
    _: &FindUsages,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let Some(request) = active_request(workspace, cx) else {
        return;
    };
    let task = cx.spawn_in(window, async move |this, cx| {
        usages(this, request, cx).await
    });
    workspace.navigation.set_pending(task);
}

/// Asks for the usages of the symbol at the cursor and shows them in a card. The card is there with
/// "Loading…" if the server takes its time; closed before the answer, it doesn't come back.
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
    let kind = ListKind::Usages { symbol };
    let mut own = cx.clone();
    let answer = async {
        match request.server.request::<References>(params).await {
            Ok(locations) => {
                let targets = locations::from_locations(locations.unwrap_or_default());
                Ok(rows_of(&this, targets, &mut own).await)
            }
            Err(error) => Err(error),
        }
    };
    futures::pin_mut!(answer);
    let wait = cx.background_executor().timer(LOADING_DELAY);
    let (answer, waiting) = match select(answer, wait).await {
        Either::Left((answer, _)) => (answer, None),
        Either::Right(((), answer)) => {
            let card = this
                .update_in(cx, |this, window, cx| {
                    open_locations(this, kind.clone(), None, window, cx);
                    this.modal_view::<UsagesCard>()
                })
                .ok()
                .flatten();
            (answer.await, card)
        }
    };
    this.update_in(cx, |this, window, cx| {
        let open = this.modal_view::<UsagesCard>();
        if waiting.is_some() && waiting != open {
            return;
        }
        match answer {
            Ok(rows) if rows.is_empty() => {
                if waiting.is_some() {
                    this.dismiss_modal(window, cx);
                }
                this.show_message(tr("No usages found").into(), cx)
            }
            Ok(rows) => match waiting {
                Some(card) => card.update(cx, |card, cx| card.set_rows(rows, cx)),
                None => open_locations(this, kind, Some(rows), window, cx),
            },
            Err(error) => {
                if waiting.is_some() {
                    this.dismiss_modal(window, cx);
                }
                report(this, "Find usages failed: {0}", &error, &request.server, cx)
            }
        }
    })
    .ok();
}

/// Reads the lines of the places in the background: open documents as they are in the editor, other
/// files from disk.
async fn rows_of(
    this: &WeakEntity<Workspace>,
    targets: Vec<NavTarget>,
    cx: &mut AsyncWindowContext,
) -> Vec<LocationRow> {
    let Ok((texts, root, first, scopes)) = this.update(cx, |this, cx| {
        let texts = this
            .editors(cx)
            .iter()
            .filter_map(|editor| {
                let document = editor.read(cx).document();
                Some((canonical(document.path()?), document.text().clone()))
            })
            .collect();
        let root = this.root().map(Path::to_path_buf);
        let first = active_place(this, cx).map(|place| canonical(&place.path));
        (texts, root, first, crate::base::markdown::scopes(cx))
    }) else {
        return Vec::new();
    };
    cx.background_spawn(async move {
        locations::rows(targets, &texts, root.as_deref(), first.as_deref(), &scopes)
    })
    .await
}

fn reformat(
    workspace: &mut Workspace,
    _: &ReformatCode,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let Some(mut request) = active_request(workspace, cx) else {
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
        let primary = editor.document().selection().primary();
        let selection = (!primary.is_empty()).then(|| {
            position::range_to_lsp(editor.document().text(), primary.from()..primary.to())
        });
        (selection, crate::editor::lsp::document_version(editor))
    };
    let can_format_range = request
        .server
        .capabilities()
        .is_some_and(|capabilities| supported(&capabilities.document_range_formatting_provider));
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
    workspace.navigation.set_pending(task);
}

/// Renaming a symbol.
fn rename_symbol(
    workspace: &mut Workspace,
    _: &RenameSymbol,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let Some(request) = active_request(workspace, cx) else {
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
        return lsp_edits::open_rename(workspace, request, None, None, window, cx);
    }
    let response = request
        .server
        .request::<PrepareRenameRequest>(request.position_params());
    let task = cx.spawn_in(window, async move |this, cx| {
        let result = response.await;
        this.update_in(cx, |this, window, cx| match result {
            Ok(Some(PrepareRenameResponse::Range(range))) => {
                lsp_edits::open_rename(this, request, Some(range), None, window, cx)
            }
            Ok(Some(PrepareRenameResponse::RangeWithPlaceholder { range, placeholder })) => {
                lsp_edits::open_rename(this, request, Some(range), Some(placeholder), window, cx)
            }
            Ok(Some(PrepareRenameResponse::DefaultBehavior { .. })) => {
                lsp_edits::open_rename(this, request, None, None, window, cx)
            }
            Ok(None) => this.show_message(tr("This symbol can't be renamed").into(), cx),
            Err(error) => report(this, "Can't rename: {0}", &error, &request.server, cx),
        })
        .ok();
    });
    workspace.navigation.set_pending(task);
}
