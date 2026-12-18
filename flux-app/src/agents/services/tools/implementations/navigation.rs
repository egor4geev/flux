use std::collections::HashMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use flux_agent::ToolOutput;
use flux_core::Rope;
use flux_lsp::lsp_types::request::{GotoDefinition, HoverRequest, References};
use flux_lsp::lsp_types::{
    GotoDefinitionParams, HoverContents, HoverParams, MarkedString, ReferenceContext,
    ReferenceParams, TextDocumentIdentifier, TextDocumentPositionParams,
};
use flux_lsp::position;
use gpui::{Context, Task};
use serde_json::Value;

use crate::agents::services::tools::{
    MAX_CODE_CHARS, Query, cut, editor_for, file_server, line_col, open_texts, resolve_path,
    resolve_position, shown,
};
use crate::editor::locations::{self, NavTarget};
use crate::editor::navigation::canonical;
use crate::workspace::Workspace;

const MAX_PLACES: usize = 100;

pub(in crate::agents::services::tools) fn navigate(
    workspace: &mut Workspace,
    query: Query,
    input: &Value,
    cx: &mut Context<Workspace>,
) -> Result<Task<ToolOutput>, String> {
    let root = workspace.root().map(Path::to_path_buf);
    let path = resolve_path(root.as_deref(), input)?;
    // The text the server has: the editor's, or the disk's for a background copy.
    let text = match editor_for(workspace, &path, cx) {
        Some(editor) => editor.read(cx).document.text().clone(),
        None => Rope::from_str(
            &std::fs::read_to_string(&path)
                .map_err(|error| format!("Can't read the file: {error}"))?,
        ),
    };
    let at = resolve_position(&text, input)?;
    let lsp_position = position::to_lsp(&text, at);
    let server = file_server(workspace, &path, cx)?;
    let texts = open_texts(workspace, cx);
    let symbol = word_at(&text, at);
    let (line, column) = line_col(&text, at);
    let shown_path = shown(&path, root.as_deref());
    Ok(cx.spawn(async move |_, cx| {
        let (server, uri) = match server.await {
            Ok(found) => found,
            Err(error) => return ToolOutput::error(error),
        };
        let document = TextDocumentPositionParams {
            text_document: TextDocumentIdentifier { uri },
            position: lsp_position,
        };
        let name = symbol.clone().unwrap_or_else(|| format!("{shown_path}:{line}:{column}"));
        let targets = match query {
            Query::Info => {
                let response = server
                    .request::<HoverRequest>(HoverParams {
                        text_document_position_params: document,
                        work_done_progress_params: Default::default(),
                    })
                    .await;
                return match response {
                    Ok(Some(hover)) => match hover_text(hover.contents) {
                        Some(info) => ToolOutput::text(format!(
                            "`{name}` at {shown_path}:{line}:{column}:\n\n{info}"
                        )),
                        None => ToolOutput::text(format!("The language server knows nothing about `{name}` there.")),
                    },
                    Ok(None) => ToolOutput::text(format!(
                        "The language server knows nothing about `{name}` at {shown_path}:{line}:{column}."
                    )),
                    Err(error) => ToolOutput::error(format!("{}: {error}", server.name())),
                };
            }
            Query::Definition => server
                .request::<GotoDefinition>(GotoDefinitionParams {
                    text_document_position_params: document,
                    work_done_progress_params: Default::default(),
                    partial_result_params: Default::default(),
                })
                .await
                .map(locations::from_definition),
            Query::Usages => server
                .request::<References>(ReferenceParams {
                    text_document_position: document,
                    work_done_progress_params: Default::default(),
                    partial_result_params: Default::default(),
                    context: ReferenceContext {
                        include_declaration: false,
                    },
                })
                .await
                .map(|locations| locations::from_locations(locations.unwrap_or_default())),
        };
        let targets = match targets {
            Ok(targets) => targets,
            Err(error) => return ToolOutput::error(format!("{}: {error}", server.name())),
        };
        if targets.is_empty() {
            return ToolOutput::text(match query {
                Query::Definition => format!("The language server found no definition of `{name}`."),
                _ => format!("The language server found no usages of `{name}`."),
            });
        }
        let what = match query {
            Query::Definition if targets.len() == 1 => format!("The definition of `{name}`:"),
            Query::Definition => format!("{} definitions of `{name}`:", targets.len()),
            _ if targets.len() == 1 => format!("1 usage of `{name}`:"),
            _ => format!("{} usages of `{name}`:", targets.len()),
        };
        let places = cx
            .background_executor()
            .spawn(async move { format_places(&targets, &texts, root.as_deref()) })
            .await;
        ToolOutput::text(format!("{what}\n{places}"))
    }))
}

/// The word under a position (the symbol's name for the answer).
fn word_at(text: &Rope, pos: usize) -> Option<String> {
    crate::editor::navigation::word_at(text, pos).map(|range| text.slice(range).to_string())
}

/// Places with their code: `path:line:column  code`, ordered by file and position; open
/// documents' text from `texts`, others read from disk.
pub(in crate::agents::services::tools) fn format_places(
    targets: &[NavTarget],
    texts: &HashMap<PathBuf, Rope>,
    root: Option<&Path>,
) -> String {
    let mut sorted: Vec<&NavTarget> = targets.iter().collect();
    sorted.sort_by(|a, b| {
        a.path
            .cmp(&b.path)
            .then_with(|| a.range.start.line.cmp(&b.range.start.line))
            .then_with(|| a.range.start.character.cmp(&b.range.start.character))
    });
    let mut read: HashMap<PathBuf, Option<Rope>> = HashMap::new();
    let mut out = String::new();
    for (index, target) in sorted.iter().enumerate() {
        if index == MAX_PLACES {
            let _ = writeln!(out, "… {} more", sorted.len() - index);
            break;
        }
        let key = canonical(&target.path);
        let text = match texts.get(&key) {
            Some(text) => Some(text.clone()),
            None => read
                .entry(key)
                .or_insert_with(|| {
                    std::fs::read_to_string(&target.path)
                        .ok()
                        .map(|text| Rope::from_str(&text))
                })
                .clone(),
        };
        let line = target.range.start.line as usize;
        let code = text
            .filter(|text| line < text.len_lines())
            .map(|text| {
                let content: String = text
                    .line(line)
                    .chars()
                    .take_while(|c| *c != '\n' && *c != '\r')
                    .collect();
                cut(content.trim(), MAX_CODE_CHARS)
            })
            .unwrap_or_default();
        let _ = writeln!(
            out,
            "{}:{}:{}  {code}",
            shown(&target.path, root),
            line + 1,
            target.range.start.character + 1
        );
    }
    out
}

/// Hover contents as Markdown for the model.
fn hover_text(contents: HoverContents) -> Option<String> {
    let marked = |marked: MarkedString| match marked {
        MarkedString::String(text) => text,
        MarkedString::LanguageString(code) => {
            format!("```{}\n{}\n```", code.language, code.value)
        }
    };
    let text = match contents {
        HoverContents::Scalar(scalar) => marked(scalar),
        HoverContents::Array(items) => items
            .into_iter()
            .map(marked)
            .collect::<Vec<_>>()
            .join("\n\n"),
        HoverContents::Markup(markup) => markup.value,
    };
    let text = text.trim().to_string();
    (!text.is_empty()).then_some(text)
}

#[cfg(test)]
mod tests {
    use super::*;
    use flux_lsp::lsp_types;

    #[test]
    fn hover_becomes_markdown() {
        let contents = HoverContents::Array(vec![
            MarkedString::LanguageString(lsp_types::LanguageString {
                language: "rust".into(),
                value: "pub fn total() -> u32".into(),
            }),
            MarkedString::String("Sums the items.".into()),
        ]);
        assert_eq!(
            hover_text(contents).unwrap(),
            "```rust\npub fn total() -> u32\n```\n\nSums the items."
        );
        assert_eq!(
            hover_text(HoverContents::Scalar(MarkedString::String(" ".into()))),
            None
        );
    }
}
