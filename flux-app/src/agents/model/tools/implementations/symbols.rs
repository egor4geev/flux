use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use flux_agent::ToolOutput;
use flux_lsp::lsp_types::{OneOf, SymbolKind, WorkspaceSymbolResponse};
use flux_lsp::{RequestError, position};
use serde_json::Value;

use crate::agents::model::tools::shown;

const MAX_SYMBOLS: usize = 60;

/// Validates the query on the calling thread before contacting servers.
pub(in crate::agents) fn symbol_query(input: &Value) -> Result<String, String> {
    let Some(query) = input["query"]
        .as_str()
        .map(str::trim)
        .filter(|q| !q.is_empty())
    else {
        return Err("`query` is required.".into());
    };
    Ok(query.to_string())
}

/// Formats the combined replies in the task that requested the symbols.
pub(in crate::agents) fn format_symbols(
    answers: Vec<Result<Option<WorkspaceSymbolResponse>, RequestError>>,
    query: &str,
    root: Option<&Path>,
) -> ToolOutput {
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
        let outside = root.is_none_or(|root| !path.starts_with(root));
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
            shown(&path, root),
            line + 1
        );
    }
    if total > MAX_SYMBOLS {
        let _ = writeln!(out, "… {} more", total - MAX_SYMBOLS);
    }
    ToolOutput::text(out)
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

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn symbol_search_requires_a_nonblank_query() {
        assert_eq!(
            symbol_query(&json!({"query":"  "})),
            Err("`query` is required.".into())
        );
        let query = symbol_query(&json!({"query":"  total "})).unwrap();
        assert_eq!(query, "total");
        assert_eq!(
            format_symbols(vec![], &query, None).text,
            "No symbols match `total`."
        );
    }
}
