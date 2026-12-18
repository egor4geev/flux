use flux_agent::{ToolOutput, ToolSpec};
use gpui::{Context, Task, Window};
use serde_json::{Value, json};

use crate::agents::services::tools::{
    Query, get_diagnostics, get_open_files, navigate, open_file, search_symbols,
};
use crate::workspace::Workspace;

/// The tools the `flux` server lists.
pub fn specs() -> Vec<ToolSpec> {
    let position = |what: &str| {
        json!({
            "type": "object",
            "properties": {
                "path": { "type": "string", "description": "The file, relative to the project root or absolute." },
                "line": { "type": "integer", "description": "The line, 1-based." },
                "symbol": { "type": "string", "description": format!("The name of the symbol on that line {what} (its first occurrence; for `a::b` or `a.b`, the last part).") },
                "column": { "type": "integer", "description": "The column of the symbol, 1-based (instead of `symbol`)." },
            },
            "required": ["path", "line"],
        })
    };
    vec![
        ToolSpec {
            name: "get_diagnostics".into(),
            title: "Get Diagnostics".into(),
            description: "The problems (errors, warnings) Flux's language servers report. Without \
                `path`: every file with problems Flux knows of (the open files and those the servers \
                checked); with `path`: that file, checked by its language server if it isn't yet. \
                Faster than a build to check code you changed.".into(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "path": { "type": "string", "description": "A file, relative to the project root or absolute." },
                },
            }),
            read_only: true,
            self_confirm: false,
        },
        ToolSpec {
            name: "open_file".into(),
            title: "Open File".into(),
            description: "Opens a file in the user's Flux editor, at a line or selecting a range. \
                Use it to show the user the code you are talking about.".into(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "path": { "type": "string", "description": "Relative to the project root or absolute." },
                    "line": { "type": "integer", "description": "1-based." },
                    "column": { "type": "integer", "description": "1-based." },
                    "end_line": { "type": "integer", "description": "Select up to this line, 1-based." },
                    "end_column": { "type": "integer", "description": "1-based, exclusive." },
                },
                "required": ["path"],
            }),
            read_only: true,
            self_confirm: false,
        },
        ToolSpec {
            name: "get_open_files".into(),
            title: "Get Open Files".into(),
            description: "The files open in the user's Flux editor, the active one first: whether \
                they have unsaved changes, the caret and the selection.".into(),
            input_schema: json!({ "type": "object", "properties": {} }),
            read_only: true,
            self_confirm: false,
        },
        ToolSpec {
            name: "find_definition".into(),
            title: "Find Definition".into(),
            description: "Where a symbol is defined, from the language server: precise where grep \
                guesses (same names, re-exports, generated code, dependencies).".into(),
            input_schema: position("to look up"),
            read_only: true,
            self_confirm: false,
        },
        ToolSpec {
            name: "find_usages".into(),
            title: "Find Usages".into(),
            description: "Every place a symbol is used in the project, from the language server \
                (the declaration itself is not listed).".into(),
            input_schema: position("to find"),
            read_only: true,
            self_confirm: false,
        },
        ToolSpec {
            name: "symbol_info".into(),
            title: "Symbol Info".into(),
            description: "The type, the signature and the documentation of a symbol, from the \
                language server.".into(),
            input_schema: position("to describe"),
            read_only: true,
            self_confirm: false,
        },
        ToolSpec {
            name: "search_symbols".into(),
            title: "Search Symbols".into(),
            description: "Types, functions and other symbols of the project whose names match a \
                query, from the running language servers.".into(),
            input_schema: json!({
                "type": "object",
                "properties": { "query": { "type": "string" } },
                "required": ["query"],
            }),
            read_only: true,
            self_confirm: false,
        },
    ]
}

/// Runs a tool Claude called ([`crate::agents::ClaudeStoreEvent::ToolCall`]).
pub fn call(
    workspace: &mut Workspace,
    tool: &str,
    input: &Value,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) -> Task<ToolOutput> {
    let result = match tool {
        "get_diagnostics" => get_diagnostics(workspace, input, cx),
        "open_file" => open_file(workspace, input, window, cx),
        "get_open_files" => Ok(Task::ready(ToolOutput::text(get_open_files(workspace, cx)))),
        "find_definition" => navigate(workspace, Query::Definition, input, cx),
        "find_usages" => navigate(workspace, Query::Usages, input, cx),
        "symbol_info" => navigate(workspace, Query::Info, input, cx),
        "search_symbols" => search_symbols(workspace, input, cx),
        tool => Err(format!("Flux has no tool {tool}.")),
    };
    result.unwrap_or_else(|error| Task::ready(ToolOutput::error(error)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_tool_has_a_schema_with_its_required_fields() {
        let specs = specs();
        assert_eq!(specs.len(), 7);
        for spec in &specs {
            assert_eq!(spec.input_schema["type"], "object", "{}", spec.name);
            assert!(spec.read_only, "{}", spec.name);
        }
    }
}
