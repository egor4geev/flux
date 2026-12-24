//! Asking the servers for actions: which ones offer them, the problems in context, and
//! constructing the popup view.

use std::ops::Range;
use std::path::Path;

use flux_lsp::lsp_types::request::CodeActionRequest;
use flux_lsp::lsp_types::{
    self, CodeActionContext, CodeActionParams, CodeActionTriggerKind, NumberOrString,
    TextDocumentIdentifier,
};
use flux_lsp::{LanguageServer, position};
use gpui::{App, Context, Entity, SharedString, WeakEntity, Window};

use crate::Editor;
use crate::diagnostics::{Diagnostic, Severity};
use crate::lsp::LspStore;
use crate::model::code_actions::{
    Group, Row, RowAction, ServerFix, best_fix, offers_code_actions, overlapping, rows_of,
    same_problem,
};
use crate::ui::code_actions::ContextActions;
use crate::ui::code_actions::implementations::bulb::line_problems;
use crate::ui::code_actions::structs::context_actions::{CodeActionMessageFn, RunCodeActionFn};
use flux_base::actions;
use flux_base::i18n::tr;

/// The servers of the document that offer code actions, each with its id.
fn code_action_servers(editor: &Editor) -> Vec<(u64, LanguageServer, lsp_types::Uri)> {
    editor
        .lsp
        .iter()
        .filter(|doc| {
            doc.server
                .capabilities()
                .is_some_and(|capabilities| offers_code_actions(&capabilities))
        })
        .map(|doc| (doc.server_id, doc.server.clone(), doc.uri.clone()))
        .collect()
}

/// Where the actions are asked for: the selection or the caret; with the caret away from the problems
/// of its line, at the first of them too — the line's bulb promises its fixes.
fn places(editor: &Editor) -> Vec<Range<usize>> {
    let selection = editor.document.selection().primary();
    let range = selection.from()..selection.to();
    let mut places = vec![range.clone()];
    if range.is_empty() && overlapping(line_problems(editor), range).next().is_none() {
        let first = line_problems(editor)
            .map(|problem| problem.range.start)
            .min();
        places.extend(first.map(|start| start..start));
    }
    places
}

/// The problems a code action request carries for server `owner`: those of the editor over
/// `range` (the caret's when it is empty), as the server sent them when they can be found (`data`
/// with them), with their current ranges.
fn context_diagnostics(
    editor: &Editor,
    owner: u64,
    reported: &[&lsp_types::Diagnostic],
    range: Range<usize>,
) -> Vec<lsp_types::Diagnostic> {
    let text = editor.document.text();
    overlapping(editor.diagnostics.iter(), range)
        .filter(|diagnostic| diagnostic.owner == owner)
        .map(|diagnostic| {
            let current = position::range_to_lsp(text, diagnostic.range.clone());
            let original = reported.iter().find(|raw| same_problem(raw, diagnostic));
            match original {
                Some(raw) => lsp_types::Diagnostic {
                    range: current,
                    ..(*raw).clone()
                },
                None => lsp_types::Diagnostic {
                    range: current,
                    severity: Some(match diagnostic.severity {
                        Severity::Error => lsp_types::DiagnosticSeverity::ERROR,
                        Severity::Warning => lsp_types::DiagnosticSeverity::WARNING,
                        Severity::Info => lsp_types::DiagnosticSeverity::INFORMATION,
                        Severity::Hint => lsp_types::DiagnosticSeverity::HINT,
                    }),
                    code: diagnostic.code.clone().map(NumberOrString::String),
                    source: diagnostic.source.clone(),
                    message: diagnostic.message.clone(),
                    ..Default::default()
                },
            }
        })
        .collect()
}

fn params(
    uri: lsp_types::Uri,
    range: lsp_types::Range,
    diagnostics: Vec<lsp_types::Diagnostic>,
    trigger: CodeActionTriggerKind,
) -> CodeActionParams {
    CodeActionParams {
        text_document: TextDocumentIdentifier { uri },
        range,
        context: CodeActionContext {
            diagnostics,
            only: None,
            trigger_kind: Some(trigger),
        },
        work_done_progress_params: Default::default(),
        partial_result_params: Default::default(),
    }
}

/// Asks the server that told of `problem` for its best fix ([`best_fix`]); `None` if it is gone or
/// offers no actions.
pub(in crate::ui) fn request_fix(
    editor: &Editor,
    problem: &Diagnostic,
) -> Option<impl Future<Output = Option<ServerFix>> + use<>> {
    let (owner, server, uri) = code_action_servers(editor)
        .into_iter()
        .find(|(owner, _, _)| *owner == problem.owner)?;
    let range = problem.range.clone();
    let lsp_range = position::range_to_lsp(editor.document.text(), range.clone());
    let diagnostics = context_diagnostics(editor, owner, &[], range);
    let params = params(
        uri,
        lsp_range,
        diagnostics,
        CodeActionTriggerKind::AUTOMATIC,
    );
    let response = server.request::<CodeActionRequest>(params);
    Some(async move {
        let items = response.await.ok()??;
        best_fix(items).map(|item| ServerFix { server, item })
    })
}

fn agent_rows(has_problems: bool, cx: &App) -> Vec<Row> {
    let mut rows = Vec::new();
    match flux_base::agent_registry::default_enabled_factory(cx) {
        Some(factory) => {
            let name = factory.descriptor().name.clone();
            if has_problems {
                rows.push(Row {
                    title: actions::label_for(actions::Ask::Fix, &name).into(),
                    group: Group::Claude,
                    disabled: None,
                    action: RowAction::Dispatch(Box::new(actions::FixWithClaude)),
                    arrived: None,
                });
            }
            rows.push(Row {
                title: actions::label_for(actions::Ask::Explain, &name).into(),
                group: Group::Claude,
                disabled: None,
                action: RowAction::Dispatch(Box::new(actions::ExplainWithClaude)),
                arrived: None,
            });
        }
        None => {
            rows.push(Row {
                title: tr("Connect an agent…").into(),
                group: Group::Claude,
                disabled: None,
                action: RowAction::Dispatch(Box::new(actions::OpenSettings)),
                arrived: None,
            });
        }
    }
    rows
}

/// Sends code action requests for `editor` at its primary selection ([`places`]) and builds the
/// popup view.
pub fn build_popup(
    editor: &Entity<Editor>,
    lsp: &Entity<LspStore>,
    on_run: RunCodeActionFn,
    on_message: CodeActionMessageFn,
    window: &mut Window,
    cx: &mut Context<ContextActions>,
) -> ContextActions {
    let (requests, severity, path) = {
        let state = editor.read(cx);
        let text = state.document.text();
        let path = state.document.path().map(Path::to_path_buf);
        let lsp_state = lsp.read(cx);
        let places = places(state);
        let mut requests = Vec::new();
        for range in &places {
            let lsp_range = position::range_to_lsp(text, range.clone());
            for (owner, server, uri) in code_action_servers(state) {
                let reported = path
                    .as_deref()
                    .map_or_else(Vec::new, |path| lsp_state.reported(owner, path));
                let diagnostics = context_diagnostics(state, owner, &reported, range.clone());
                let params = params(uri, lsp_range, diagnostics, CodeActionTriggerKind::INVOKED);
                let response = server.request::<CodeActionRequest>(params);
                requests.push((server, response));
            }
        }
        let severity = places
            .into_iter()
            .flat_map(|range| overlapping(state.diagnostics.iter(), range))
            .map(|diagnostic| diagnostic.severity)
            .min();
        (requests, severity, path)
    };
    let waiting = if requests.is_empty() && path.is_some() {
        lsp.read(cx).waiting(editor.entity_id())
    } else {
        None
    };
    let pending = requests.len();
    let mut popup = ContextActions {
        focus_handle: cx.focus_handle(),
        previous_focus: window.focused(cx),
        on_run,
        on_message,
        rows: agent_rows(
            severity.is_some_and(|severity| severity <= Severity::Warning),
            cx,
        ),
        severity,
        pending,
        waiting: waiting.map(SharedString::from),
        query: String::new(),
        selected: 0,
        moved: false,
        grown: None,
        _requests: Vec::new(),
    };
    for (server, response) in requests {
        popup._requests.push(cx.spawn(
            async move |popup: WeakEntity<ContextActions>, cx: &mut gpui::AsyncApp| {
                let items = match response.await {
                    Ok(items) => items.unwrap_or_default(),
                    Err(error) => {
                        if !error.is_outdated() {
                            eprintln!("flux: code actions of {}: {error}", server.name());
                        }
                        Vec::new()
                    }
                };
                popup
                    .update(cx, |popup, cx| popup.add(rows_of(&server, items), cx))
                    .ok();
            },
        ));
    }
    popup
}
