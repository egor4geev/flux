//! Asking the servers for actions: which ones offer them, the problems in context.

use std::path::Path;

use flux_lsp::lsp_types::request::CodeActionRequest;
use flux_lsp::lsp_types::{
    self, CodeActionContext, CodeActionParams, CodeActionProviderCapability, CodeActionTriggerKind,
    NumberOrString, ServerCapabilities, TextDocumentIdentifier,
};
use flux_lsp::{LanguageServer, position};
use gpui::{Context, SharedString, WeakEntity, Window};

use crate::agents::actions;
use crate::base::popup;
use crate::editor::Editor;
use crate::editor::diagnostics::{Diagnostic, Severity};
use crate::editor::ui::code_actions::{ContextActions, Group, Row, RowAction, rows_of};
use crate::i18n::tr;
use crate::workspace::Workspace;

// --- Asking the servers ---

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

fn offers_code_actions(capabilities: &ServerCapabilities) -> bool {
    match &capabilities.code_action_provider {
        Some(CodeActionProviderCapability::Simple(offers)) => *offers,
        Some(CodeActionProviderCapability::Options(_)) => true,
        None => false,
    }
}

pub(in crate::editor::ui::code_actions) fn resolves_code_actions(
    capabilities: &ServerCapabilities,
) -> bool {
    matches!(
        &capabilities.code_action_provider,
        Some(CodeActionProviderCapability::Options(options)) if options.resolve_provider == Some(true)
    )
}

/// The problems a code action request carries for server `owner`: those of the editor over
/// `range` (the caret's when it is empty), as the server published them when they can be found
/// (with `data`), with their current ranges.
fn context_diagnostics(
    editor: &Editor,
    owner: u64,
    published: Option<&[lsp_types::Diagnostic]>,
    range: std::ops::Range<usize>,
) -> Vec<lsp_types::Diagnostic> {
    let text = editor.document.text();
    overlapping(editor.diagnostics.iter(), range)
        .filter(|diagnostic| diagnostic.owner == owner)
        .map(|diagnostic| {
            let current = position::range_to_lsp(text, diagnostic.range.clone());
            let original = published
                .and_then(|published| published.iter().find(|raw| same_problem(raw, diagnostic)));
            match original {
                Some(raw) => lsp_types::Diagnostic {
                    range: current,
                    ..raw.clone()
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

/// The diagnostics over a range: touching the caret when it is empty.
pub(crate) fn overlapping<'a>(
    diagnostics: impl Iterator<Item = &'a Diagnostic>,
    range: std::ops::Range<usize>,
) -> impl Iterator<Item = &'a Diagnostic> {
    diagnostics.filter(move |diagnostic| {
        let d = &diagnostic.range;
        if range.is_empty() {
            (d.start <= range.start && range.start <= d.end) || d.start == range.start
        } else {
            d.start < range.end && range.start < d.end.max(d.start + 1)
        }
    })
}

/// A published diagnostic is the editor's (same message and severity, code and source).
fn same_problem(raw: &lsp_types::Diagnostic, diagnostic: &Diagnostic) -> bool {
    let code = raw.code.as_ref().map(|code| match code {
        NumberOrString::Number(n) => n.to_string(),
        NumberOrString::String(s) => s.clone(),
    });
    raw.message == diagnostic.message && code == diagnostic.code && raw.source == diagnostic.source
}

/// ⌥↵: asks the servers of the focused document and shows the popup at the caret.
pub(crate) fn show(workspace: &mut Workspace, window: &mut Window, cx: &mut Context<Workspace>) {
    let editor = workspace
        .editors(cx)
        .into_iter()
        .find(|editor| editor.read(cx).focus_handle.is_focused(window))
        .or_else(|| workspace.active_editor());
    let Some(editor) = editor else {
        return;
    };
    let (requests, has_problems, path) = {
        let state = editor.read(cx);
        if state.read_only {
            return;
        }
        let selection = state.document.selection().primary();
        let range = selection.from()..selection.to();
        let text = state.document.text();
        let lsp_range = position::range_to_lsp(text, range.clone());
        let path = state.document.path().map(Path::to_path_buf);
        let lsp = workspace.lsp.read(cx);
        let requests: Vec<_> = code_action_servers(state)
            .into_iter()
            .map(|(owner, server, uri)| {
                let published = path.as_deref().and_then(|path| lsp.published(owner, path));
                let diagnostics = context_diagnostics(state, owner, published, range.clone());
                let params = CodeActionParams {
                    text_document: TextDocumentIdentifier { uri },
                    range: lsp_range,
                    context: CodeActionContext {
                        diagnostics,
                        only: None,
                        trigger_kind: Some(CodeActionTriggerKind::INVOKED),
                    },
                    work_done_progress_params: Default::default(),
                    partial_result_params: Default::default(),
                };
                let response = server.request::<CodeActionRequest>(params);
                (server, response)
            })
            .collect();
        let has_problems = overlapping(state.diagnostics.iter(), range)
            .any(|diagnostic| diagnostic.severity <= Severity::Warning);
        (requests, has_problems, path)
    };
    let waiting = if requests.is_empty() && path.is_some() {
        workspace.lsp.read(cx).waiting(editor.entity_id())
    } else {
        None
    };
    let mut claude_rows = Vec::new();
    match crate::base::agent_registry::default_enabled_factory(cx) {
        Some(factory) => {
            let name = factory.descriptor().name.clone();
            if has_problems {
                claude_rows.push(Row {
                    title: actions::label_for(actions::Ask::Fix, &name).into(),
                    group: Group::Claude,
                    disabled: None,
                    action: RowAction::Dispatch(Box::new(actions::FixWithClaude)),
                    arrived: None,
                });
            }
            claude_rows.push(Row {
                title: actions::label_for(actions::Ask::Explain, &name).into(),
                group: Group::Claude,
                disabled: None,
                action: RowAction::Dispatch(Box::new(actions::ExplainWithClaude)),
                arrived: None,
            });
        }
        None => {
            claude_rows.push(Row {
                title: tr("Connect an agent…").into(),
                group: Group::Claude,
                disabled: None,
                action: RowAction::Dispatch(Box::new(crate::agents::OpenSettings)),
                arrived: None,
            });
        }
    }
    let anchor = popup::caret_point(workspace, window, cx);
    let this = cx.entity().downgrade();
    let pending = requests.len();
    workspace.toggle_modal::<ContextActions>(window, cx, move |window, cx| {
        let mut popup = ContextActions {
            focus_handle: cx.focus_handle(),
            previous_focus: window.focused(cx),
            workspace: this,
            rows: claude_rows,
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
    });
    if let Some(anchor) = anchor {
        workspace.anchor_modal(anchor);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn diagnostics_over_the_caret_or_the_selection() {
        let make = |range: std::ops::Range<usize>| Diagnostic {
            range,
            severity: Severity::Error,
            message: "m".into(),
            source: None,
            code: None,
            owner: 1,
        };
        let items = [make(4..8), make(10..10), make(20..25)];
        let at = |range: std::ops::Range<usize>| {
            overlapping(items.iter(), range)
                .map(|d| d.range.start)
                .collect::<Vec<_>>()
        };
        // The caret inside, at either end of a problem, or at an empty one.
        assert_eq!(at(5..5), [4]);
        assert_eq!(at(8..8), [4]);
        assert_eq!(at(10..10), [10]);
        assert_eq!(at(15..15), Vec::<usize>::new());
        // A selection across problems.
        assert_eq!(at(6..21), [4, 10, 20]);
        assert_eq!(at(8..10), Vec::<usize>::new());
    }

    #[test]
    fn a_published_problem_is_found_by_message_code_and_source() {
        let ours = Diagnostic {
            range: 0..1,
            severity: Severity::Warning,
            message: "`os` imported but unused".into(),
            source: Some("Ruff".into()),
            code: Some("F401".into()),
            owner: 2,
        };
        let raw = lsp_types::Diagnostic {
            message: "`os` imported but unused".into(),
            source: Some("Ruff".into()),
            code: Some(NumberOrString::String("F401".into())),
            data: Some(serde_json::json!({ "fix": "remove" })),
            ..Default::default()
        };
        assert!(same_problem(&raw, &ours));
        let other = lsp_types::Diagnostic {
            message: "something else".into(),
            ..raw.clone()
        };
        assert!(!same_problem(&other, &ours));
    }
}
