use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::time::Duration;

use gpui::{App, Context, Entity, Task};

use crate::agents::services::tools::{
    Problem, editor_for, editor_problems, normalized, shown, wait,
};
use crate::editor::diagnostics::Severity;
use crate::editor::lsp::LspStore;
use crate::workspace::Workspace;

/// How long the edit hook waits for the problems of the new text, then for a second report
/// (rust-analyzer reports its own analysis, then `cargo check`).
const AFTER_EDIT_WAIT: Duration = Duration::from_millis(2500);

const SETTLE_WAIT: Duration = Duration::from_millis(300);

const MAX_NEW_ERRORS: usize = 20;

// --- After an edit ---

/// After an edit of Claude to `path`: the errors its language server now reports there that weren't
/// there before, as a note for Claude; `None` — none, no server, the document has unsaved changes of
/// the user, or the setting is off.
/// Counts current LSP errors across `paths` when at least one file is served by an active LSP.
pub fn count_errors_in_files(workspace: &Workspace, paths: &[PathBuf], cx: &App) -> Option<usize> {
    let lsp = &workspace.lsp;
    let mut served_any = false;
    let mut errors = 0usize;
    for path in paths {
        if !lsp.read(cx).serves(path) {
            continue;
        }
        served_any = true;
        let norm = normalized(path);
        let problems = match editor_for(workspace, &norm, cx) {
            Some(editor) => editor_problems(editor.read(cx)),
            None => known_problems(lsp, &norm, cx),
        };
        errors += problems
            .into_iter()
            .filter(|p| p.severity == Severity::Error)
            .count();
    }
    served_any.then_some(errors)
}

pub fn after_edit(
    workspace: &mut Workspace,
    path: &Path,
    cx: &mut Context<Workspace>,
) -> Task<Option<String>> {
    if !crate::base::settings::claude(cx).report_problems {
        return Task::ready(None);
    }
    let lsp = workspace.lsp.clone();
    if !lsp.read(cx).serves(path) {
        return Task::ready(None);
    }
    let path = normalized(path);
    let root = workspace.root().map(Path::to_path_buf);
    let editor = editor_for(workspace, &path, cx);
    // The errors of the text before the edit.
    let before: Vec<Problem> = match &editor {
        Some(editor) => editor_problems(editor.read(cx)),
        None => known_problems(&lsp, &path, cx),
    }
    .into_iter()
    .filter(|problem| problem.severity == Severity::Error)
    .collect();
    // The new text reaches the servers: the open document takes it now (as `sync_documents`
    // would a moment later), a background copy is told, an unopened file is opened.
    match &editor {
        Some(editor) => {
            if editor.read(cx).document.is_modified() {
                return Task::ready(None);
            }
            let Ok(content) = std::fs::read_to_string(&path) else {
                return Task::ready(None);
            };
            let mtime = crate::editor::file_mtime(&path);
            editor.update(cx, |editor, cx| {
                if editor.document.text() != content.as_str() {
                    editor.reload(&content, cx);
                }
                editor.disk_mtime = mtime;
            });
            if lsp.read(cx).file_server(&path, cx).is_none() {
                return Task::ready(None);
            }
        }
        None => {
            let refreshed = lsp.update(cx, |lsp, cx| lsp.refresh_background(&path, cx));
            if !refreshed && !lsp.update(cx, |lsp, cx| lsp.open_background(&path, cx)) {
                return Task::ready(None);
            }
        }
    }
    let waiter = lsp.update(cx, |lsp, _| lsp.wait_diagnostics(&path));
    cx.spawn(async move |this, cx| {
        if !wait(waiter, AFTER_EDIT_WAIT, cx).await {
            return None;
        }
        // A second report may follow at once (rust-analyzer: its analysis, then `cargo check`).
        let second = lsp.update(cx, |lsp, _| lsp.wait_diagnostics(&path)).ok()?;
        wait(second, SETTLE_WAIT, cx).await;
        let after: Vec<Problem> = this
            .update(cx, |workspace, cx| match editor_for(workspace, &path, cx) {
                Some(editor) => editor_problems(editor.read(cx)),
                None => known_problems(&lsp, &path, cx),
            })
            .ok()?
            .into_iter()
            .filter(|problem| problem.severity == Severity::Error)
            .collect();
        new_errors_note(&shown(&path, root.as_deref()), &before, &after)
    })
}

/// The problems the servers published for a file no editor has open.
fn known_problems(lsp: &Entity<LspStore>, path: &Path, cx: &App) -> Vec<Problem> {
    lsp.read(cx)
        .unopened_diagnostics()
        .into_iter()
        .filter(|(known, ..)| known == path)
        .flat_map(|(_, _, diagnostics)| diagnostics)
        .map(|diagnostic| Problem::from_lsp(&diagnostic))
        .collect()
}

/// The note for Claude: the errors of `after` that `before` didn't have (by message and origin,
/// counted — positions move with the edit); `None` without new ones.
pub(in crate::agents::services::tools) fn new_errors_note(
    shown_path: &str,
    before: &[Problem],
    after: &[Problem],
) -> Option<String> {
    let mut old: Vec<(&str, Option<&str>)> = before
        .iter()
        .map(|problem| (problem.message.as_str(), problem.origin.as_deref()))
        .collect();
    let mut new = Vec::new();
    for problem in after {
        let key = (problem.message.as_str(), problem.origin.as_deref());
        match old.iter().position(|known| *known == key) {
            Some(at) => {
                old.remove(at);
            }
            None => new.push(problem),
        }
    }
    if new.is_empty() {
        return None;
    }
    let count = new.len();
    let mut note = format!(
        "Flux: the language server now reports {count} new error{} in {shown_path} after this edit:\n",
        if count == 1 { "" } else { "s" }
    );
    for problem in new.iter().take(MAX_NEW_ERRORS) {
        let _ = writeln!(note, "- {}", problem.line());
    }
    if count > MAX_NEW_ERRORS {
        let _ = writeln!(note, "… {} more", count - MAX_NEW_ERRORS);
    }
    let older = after.len() - count;
    if older > 0 {
        let _ = writeln!(
            note,
            "({older} other error{} in the file {} there before the edit.)",
            if older == 1 { "" } else { "s" },
            if older == 1 { "was" } else { "were" }
        );
    }
    Some(note)
}
