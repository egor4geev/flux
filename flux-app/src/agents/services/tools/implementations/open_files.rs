use std::fmt::Write as _;
use std::path::Path;

use flux_agent::ToolOutput;
use gpui::{App, Context, Entity, Task, Window};
use serde_json::Value;

use crate::agents::services::tools::{line_col, resolve_path, shown};
use crate::editor::Editor;
use crate::workspace::Workspace;

// --- open_file ---

pub(in crate::agents::services::tools) fn open_file(
    workspace: &mut Workspace,
    input: &Value,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) -> Result<Task<ToolOutput>, String> {
    let root = workspace.root().map(Path::to_path_buf);
    let path = resolve_path(root.as_deref(), input)?;
    let number = |key: &str| input[key].as_u64().map(|n| (n as usize).max(1));
    let line = number("line");
    let column = number("column").unwrap_or(1);
    let end = number("end_line").map(|end_line| (end_line, number("end_column")));
    let shown_path = shown(&path, root.as_deref());
    let text = match (line, end) {
        (None, _) => format!("Opened {shown_path} in the editor."),
        (Some(line), None) => format!("Opened {shown_path} at line {line} in the editor."),
        (Some(line), Some((end_line, _))) => {
            format!("Opened {shown_path} in the editor, lines {line}–{end_line} selected.")
        }
    };
    let select = move |editor: &Entity<Editor>, cx: &mut App| {
        let Some(line) = line else {
            return;
        };
        editor.update(cx, |editor, cx| {
            let start = editor.position(line - 1, column - 1);
            let end = match end {
                Some((end_line, end_column)) => {
                    editor.position(end_line - 1, end_column.map_or(usize::MAX, |c| c - 1))
                }
                None => start,
            };
            editor.select_range(start..end.max(start), cx);
        });
    };
    // A chat in an editor tab in front stays in front (part 10.2): the file waits in the tab
    // next to it.
    if workspace.chat_in_front() {
        workspace.open_behind(path, window, cx, select);
        let text = format!("{text} Its tab is next to the user's chat, which stays in front.");
        return Ok(Task::ready(ToolOutput::text(text)));
    }
    // The keyboard stays where it was (the chat's field): the user reads the file while answering.
    workspace.open_and(path, false, window, cx, move |workspace, cx| {
        if let Some(editor) = workspace.active_editor() {
            select(&editor, cx);
        }
    });
    Ok(Task::ready(ToolOutput::text(text)))
}

// --- get_open_files ---

pub(in crate::agents::services::tools) fn get_open_files(
    workspace: &Workspace,
    cx: &App,
) -> String {
    let root = workspace.root();
    let active = workspace.active_editor();
    let mut editors = workspace.editors(cx);
    // The active one first.
    if let Some(active) = &active
        && let Some(at) = editors.iter().position(|editor| editor == active)
    {
        let editor = editors.remove(at);
        editors.insert(0, editor);
    }
    if editors.is_empty() {
        return "No files are open in the editor.".into();
    }
    let mut out = String::from("Files open in the editor (the active one first):\n");
    for editor in &editors {
        let is_active = active.as_ref() == Some(editor);
        let editor = editor.read(cx);
        let document = &editor.document;
        let name = document
            .path()
            .map_or_else(|| document.display_name(), |path| shown(path, root));
        let text = document.text();
        let selection = document.selection().primary();
        let mut notes = Vec::new();
        if is_active {
            notes.push("active".to_string());
        }
        if document.is_modified() {
            notes.push("unsaved changes".to_string());
        }
        let (line, column) = line_col(text, selection.head);
        let mut place = format!("caret {line}:{column}");
        if selection.from() != selection.to() {
            let (from_line, from_column) = line_col(text, selection.from());
            let (to_line, to_column) = line_col(text, selection.to());
            let _ = write!(
                place,
                ", selection {from_line}:{from_column}–{to_line}:{to_column}"
            );
        }
        let notes = if notes.is_empty() {
            String::new()
        } else {
            format!(" ({})", notes.join(", "))
        };
        let _ = writeln!(out, "- {name}{notes} — {place}");
    }
    out
}
