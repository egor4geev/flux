use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use flux_core::Rope;

use crate::agents::model::tools::{Problem, line_col, shown};
use crate::editor::diagnostics::{Diagnostics, Severity};

/// The most lines of problems and places an answer lists.
const MAX_PROBLEMS: usize = 200;

pub(in crate::agents::model::tools) fn origin(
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
/// Converts diagnostic ranges to positions on the calling thread.
pub(in crate::agents) fn document_problems(text: &Rope, diagnostics: &Diagnostics) -> Vec<Problem> {
    diagnostics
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

/// Orders the collected files and their problems on the calling thread.
pub(in crate::agents) fn sort_problems(files: &mut [(PathBuf, Vec<Problem>)]) {
    for (_, problems) in files.iter_mut() {
        problems.sort_by_key(|problem| (problem.severity, problem.line, problem.column));
    }
    files.sort_by(|a, b| a.0.cmp(&b.0));
}

/// Formats the project report on the calling thread.
pub(in crate::agents) fn diagnostics_text(
    files: &[(PathBuf, Vec<Problem>)],
    no_servers: bool,
    root: Option<&Path>,
) -> String {
    if files.is_empty() {
        match no_servers {
            true => "No language server is running yet, so there are no problems to report. \
                    Ask for a file (`path`) to have it checked."
                .to_string(),
            false => "No problems in the files the language servers have checked.".to_string(),
        }
    } else {
        format_problems(files, root)
    }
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

pub(in crate::agents) fn one_file(
    shown_path: &str,
    path: &Path,
    problems: Vec<Problem>,
    root: Option<&Path>,
) -> String {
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
    use crate::agents::model::tools::new_errors_note;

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

    #[test]
    fn project_report_orders_files_and_problems() {
        let mut files = vec![
            (
                PathBuf::from("b.rs"),
                vec![problem(1, Severity::Error, "b")],
            ),
            (
                PathBuf::from("a.rs"),
                vec![
                    problem(1, Severity::Warning, "warning"),
                    problem(2, Severity::Error, "error"),
                ],
            ),
        ];
        sort_problems(&mut files);
        let text = diagnostics_text(&files, false, None);
        assert!(text.starts_with("a.rs — 1 error, 1 warning\n  2:5 error: error"));
        assert!(text.contains("\nb.rs — 1 error\n"));
    }
}
