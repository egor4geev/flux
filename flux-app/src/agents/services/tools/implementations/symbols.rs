use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use flux_agent::ToolOutput;
use flux_lsp::lsp_types::request::WorkspaceSymbolRequest;
use flux_lsp::lsp_types::{OneOf, SymbolKind, WorkspaceSymbolParams, WorkspaceSymbolResponse};
use flux_lsp::{LanguageServer, position};
use gpui::{Context, Task};
use serde_json::Value;

use crate::agents::services::tools::shown;
use crate::workspace::Workspace;

const MAX_SYMBOLS: usize = 60;

// --- search_symbols ---

pub(in crate::agents::services::tools) fn search_symbols(
    workspace: &mut Workspace,
    input: &Value,
    cx: &mut Context<Workspace>,
) -> Result<Task<ToolOutput>, String> {
    let Some(query) = input["query"]
        .as_str()
        .map(str::trim)
        .filter(|q| !q.is_empty())
    else {
        return Err("`query` is required.".into());
    };
    let query = query.to_string();
    let root = workspace.root().map(Path::to_path_buf);
    let servers = workspace.lsp.read(cx).running_servers();
    let servers: Vec<LanguageServer> = servers
        .into_iter()
        .filter(|server| {
            server.capabilities().is_some_and(|capabilities| {
                matches!(
                    capabilities.workspace_symbol_provider,
                    Some(OneOf::Left(true) | OneOf::Right(_))
                )
            })
        })
        .collect();
    if servers.is_empty() {
        return Err(
            "No language server that searches symbols is running yet: open a file of the \
            project (or ask `get_diagnostics` for one) to start its server."
                .into(),
        );
    }
    Ok(cx.spawn(async move |_, _| {
        let requests: Vec<_> = servers
            .iter()
            .map(|server| {
                server.request::<WorkspaceSymbolRequest>(WorkspaceSymbolParams {
                    query: query.clone(),
                    work_done_progress_params: Default::default(),
                    partial_result_params: Default::default(),
                })
            })
            .collect();
        let answers = futures::future::join_all(requests).await;
        let mut symbols: Vec<(String, SymbolKind, Option<String>, PathBuf, u32)> = Vec::new();
        for answer in answers.into_iter().flatten().flatten() {
            match answer {
                WorkspaceSymbolResponse::Flat(items) => {
                    for item in items {
                        if let Some(path) = position::path_from_uri(&item.location.uri) {
                            symbols.push((
                                item.name,
                                item.kind,
                                item.container_name,
                                path,
                                item.location.range.start.line,
                            ));
                        }
                    }
                }
                WorkspaceSymbolResponse::Nested(items) => {
                    for item in items {
                        let (uri, line) = match item.location {
                            OneOf::Left(location) => (location.uri, location.range.start.line),
                            OneOf::Right(location) => (location.uri, 0),
                        };
                        if let Some(path) = position::path_from_uri(&uri) {
                            symbols.push((item.name, item.kind, item.container_name, path, line));
                        }
                    }
                }
            }
        }
        if symbols.is_empty() {
            return ToolOutput::text(format!("No symbols match `{query}`."));
        }
        // Inside the project first.
        symbols.sort_by_key(|(name, _, _, path, line)| {
            let outside = root.as_deref().is_none_or(|root| !path.starts_with(root));
            (outside, name.len(), path.clone(), *line)
        });
        let total = symbols.len();
        let mut out = format!(
            "{total} symbol{} matching `{query}`:\n",
            if total == 1 { "" } else { "s" }
        );
        for (name, kind, container, path, line) in symbols.into_iter().take(MAX_SYMBOLS) {
            let container = container
                .filter(|container| !container.is_empty())
                .map(|container| format!(" in {container}"))
                .unwrap_or_default();
            let _ = writeln!(
                out,
                "- {name} ({}){container} — {}:{}",
                kind_name(kind),
                shown(&path, root.as_deref()),
                line + 1
            );
        }
        if total > MAX_SYMBOLS {
            let _ = writeln!(out, "… {} more", total - MAX_SYMBOLS);
        }
        ToolOutput::text(out)
    }))
}

fn kind_name(kind: SymbolKind) -> &'static str {
    match kind {
        SymbolKind::FILE => "file",
        SymbolKind::MODULE => "module",
        SymbolKind::NAMESPACE => "namespace",
        SymbolKind::PACKAGE => "package",
        SymbolKind::CLASS => "class",
        SymbolKind::METHOD => "method",
        SymbolKind::PROPERTY => "property",
        SymbolKind::FIELD => "field",
        SymbolKind::CONSTRUCTOR => "constructor",
        SymbolKind::ENUM => "enum",
        SymbolKind::INTERFACE => "interface",
        SymbolKind::FUNCTION => "function",
        SymbolKind::VARIABLE => "variable",
        SymbolKind::CONSTANT => "constant",
        SymbolKind::STRING => "string",
        SymbolKind::NUMBER => "number",
        SymbolKind::BOOLEAN => "boolean",
        SymbolKind::ARRAY => "array",
        SymbolKind::OBJECT => "object",
        SymbolKind::KEY => "key",
        SymbolKind::NULL => "null",
        SymbolKind::ENUM_MEMBER => "enum member",
        SymbolKind::STRUCT => "struct",
        SymbolKind::EVENT => "event",
        SymbolKind::OPERATOR => "operator",
        SymbolKind::TYPE_PARAMETER => "type parameter",
        _ => "symbol",
    }
}
