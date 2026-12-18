use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::time::Duration;

use flux_agent::ToolOutput;
use gpui::{App, Context, Task};
use serde_json::Value;

use crate::agents::services::tools::{
    Problem, editor_for, file_server, line_col, resolve_path, server_problem, shown, wait,
};
use crate::editor::Editor;
use crate::editor::diagnostics::{KnownFile, Severity};
use crate::workspace::Workspace;

/// How long `get_diagnostics` waits for the problems of a file it just opened.
const DIAGNOSTICS_WAIT: Duration = Duration::from_secs(3);

/// The most lines of problems and places an answer lists.
const MAX_PROBLEMS: usize = 200;

pub(in crate::agents::services::tools) fn origin(
    source: Option<&str>,
    code: Option<String>,
) -> Option<String> {
    let origin = [source.map(str::to_string), code]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" ");
    (!origin.is_empty()).then_some(origin)
}

/// The problems of an open document, hints left out.
pub(in crate::agents::services::tools) fn editor_problems(editor: &Editor) -> Vec<Problem> {
    let text = editor.document.text();
    editor
        .diagnostics
        .iter()
        .filter(|diagnostic| diagnostic.severity != Severity::Hint)
        .map(|diagnostic| {
            let (line, column) = line_col(text, diagnostic.range.start);
            Problem {
                line,
                column,
                severity: diagnostic.severity,
                message: diagnostic.message.clone(),
                origin: origin(diagnostic.source.as_deref(), diagnostic.code.clone()),
            }
        })
        .collect()
}

/// The problems known for every file: open documents, then the files only the servers checked.
fn all_problems(workspace: &Workspace, cx: &App) -> Vec<(PathBuf, Vec<Problem>)> {
    let mut files: Vec<(PathBuf, Vec<Problem>)> = Vec::new();
    for (path, known) in crate::editor::diagnostics::known_files(workspace, cx) {
        let problems: Vec<Problem> = match known {
            KnownFile::Open(editor) => editor_problems(editor.read(cx)),
            KnownFile::Published(diagnostics) => diagnostics
                .iter()
                .map(Problem::from_lsp)
                .filter(|problem| problem.severity != Severity::Hint)
                .collect(),
        };
        if !problems.is_empty() {
            files.push((path, problems));
        }
    }
    for (_, problems) in &mut files {
        problems.sort_by_key(|problem| (problem.severity, problem.line, problem.column));
    }
    files.sort_by(|a, b| a.0.cmp(&b.0));
    files
}

/// Problems of files, for the model: a heading per file with its counts, a line per problem.
fn format_problems(files: &[(PathBuf, Vec<Problem>)], root: Option<&Path>) -> String {
    let mut out = String::new();
    let mut listed = 0;
    let total: usize = files.iter().map(|(_, problems)| problems.len()).sum();
    for (path, problems) in files {
        let errors = problems
            .iter()
            .filter(|p| p.severity == Severity::Error)
            .count();
        let warnings = problems
            .iter()
            .filter(|p| p.severity == Severity::Warning)
            .count();
        let _ = writeln!(
            out,
            "{} — {}",
            shown(path, root),
            counts(errors, warnings, problems.len() - errors - warnings)
        );
        for problem in problems {
            if listed == MAX_PROBLEMS {
                let _ = writeln!(out, "… {} more", total - listed);
                return out;
            }
            let _ = writeln!(out, "  {}", problem.line());
            listed += 1;
        }
    }
    out
}

fn counts(errors: usize, warnings: usize, other: usize) -> String {
    let plural =
        |n: usize, one: &str, many: &str| format!("{n} {}", if n == 1 { one } else { many });
    let mut parts = Vec::new();
    if errors > 0 {
        parts.push(plural(errors, "error", "errors"));
    }
    if warnings > 0 {
        parts.push(plural(warnings, "warning", "warnings"));
    }
    if other > 0 {
        parts.push(plural(other, "note", "notes"));
    }
    parts.join(", ")
}

pub(in crate::agents::services::tools) fn get_diagnostics(
    workspace: &mut Workspace,
    input: &Value,
    cx: &mut Context<Workspace>,
) -> Result<Task<ToolOutput>, String> {
    let root = workspace.root().map(Path::to_path_buf);
    if input["path"]
        .as_str()
        .is_none_or(|path| path.trim().is_empty())
    {
        let files = all_problems(workspace, cx);
        let running = workspace.lsp.read(cx).running_servers();
        let text = if files.is_empty() {
            match running.is_empty() {
                true => "No language server is running yet, so there are no problems to report. \
                    Ask for a file (`path`) to have it checked."
                    .to_string(),
                false => "No problems in the files the language servers have checked.".to_string(),
            }
        } else {
            format_problems(&files, root.as_deref())
        };
        return Ok(Task::ready(ToolOutput::text(text)));
    }
    let path = resolve_path(root.as_deref(), input)?;
    let shown_path = shown(&path, root.as_deref());
    // An open document: the editor has the problems of its text (unsaved changes included).
    if let Some(editor) = editor_for(workspace, &path, cx) {
        let lsp = workspace.lsp.read(cx);
        if lsp.file_server(&path, cx).is_none() {
            return Err(server_problem(lsp, &path, &shown_path));
        }
        let problems = editor_problems(editor.read(cx));
        return Ok(Task::ready(ToolOutput::text(one_file(
            &shown_path,
            &path,
            problems,
            root.as_deref(),
        ))));
    }
    let lsp = workspace.lsp.clone();
    let opened_before = lsp.read(cx).file_server(&path, cx).is_some();
    let known = || {
        lsp.read(cx)
            .unopened_diagnostics()
            .into_iter()
            .filter(|(known, ..)| *known == path)
            .flat_map(|(_, _, diagnostics)| diagnostics)
            .collect::<Vec<_>>()
    };
    if opened_before {
        let problems = known().iter().map(Problem::from_lsp).collect();
        return Ok(Task::ready(ToolOutput::text(one_file(
            &shown_path,
            &path,
            problems,
            root.as_deref(),
        ))));
    }
    let waiter = lsp.update(cx, |lsp, _| lsp.wait_diagnostics(&path));
    let server = file_server(workspace, &path, cx)?;
    Ok(cx.spawn(async move |_, cx| {
        if let Err(error) = server.await {
            return ToolOutput::error(error);
        }
        let reported = wait(waiter, DIAGNOSTICS_WAIT, cx).await;
        let problems: Vec<Problem> = lsp
            .read_with(cx, |lsp, _| {
                lsp.unopened_diagnostics()
                    .into_iter()
                    .filter(|(known, ..)| *known == path)
                    .flat_map(|(_, _, diagnostics)| diagnostics)
                    .map(|diagnostic| Problem::from_lsp(&diagnostic))
                    .filter(|problem| problem.severity != Severity::Hint)
                    .collect()
            })
            .unwrap_or_default();
        if !reported && problems.is_empty() {
            return ToolOutput::text(format!(
                "The language server hasn't reported on {shown_path} yet (it may still be \
                 indexing the project); try again shortly."
            ));
        }
        ToolOutput::text(one_file(&shown_path, &path, problems, root.as_deref()))
    }))
}

fn one_file(shown_path: &str, path: &Path, problems: Vec<Problem>, root: Option<&Path>) -> String {
    let mut problems: Vec<Problem> = problems
        .into_iter()
        .filter(|problem| problem.severity != Severity::Hint)
        .collect();
    if problems.is_empty() {
        return format!("No problems in {shown_path}.");
    }
    problems.sort_by_key(|problem| (problem.severity, problem.line, problem.column));
    format_problems(&[(path.to_path_buf(), problems)], root)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agents::services::tools::new_errors_note;

    fn problem(line: usize, severity: Severity, message: &str) -> Problem {
        Problem {
            line,
            column: 5,
            severity,
            message: message.into(),
            origin: Some("rustc E0308".into()),
        }
    }

    #[test]
    fn problems_read_as_lines_per_file() {
        let root = Path::new("/p");
        let files = vec![(
            PathBuf::from("/p/src/main.rs"),
            vec![
                problem(3, Severity::Error, "mismatched types\nexpected `u32`"),
                problem(9, Severity::Warning, "unused variable"),
            ],
        )];
        assert_eq!(
            format_problems(&files, Some(root)),
            "src/main.rs — 1 error, 1 warning\n  3:5 error: mismatched types expected `u32` \
             [rustc E0308]\n  9:5 warning: unused variable [rustc E0308]\n"
        );
    }

    #[test]
    fn only_new_errors_are_told() {
        let before = vec![problem(3, Severity::Error, "mismatched types")];
        let after = vec![
            problem(4, Severity::Error, "mismatched types"),
            problem(7, Severity::Error, "cannot find value `totl` in this scope"),
        ];
        let note = new_errors_note("src/lib.rs", &before, &after).unwrap();
        assert!(
            note.starts_with("Flux: the language server now reports 1 new error in src/lib.rs")
        );
        assert!(note.contains("- 7:5 error: cannot find value `totl` in this scope"));
        assert!(note.contains("(1 other error in the file was there before the edit.)"));
        assert_eq!(new_errors_note("src/lib.rs", &after, &before), None);
        assert_eq!(new_errors_note("src/lib.rs", &[], &[]), None);
    }
}
