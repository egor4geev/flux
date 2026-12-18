//! A request's text and title, and the problems it lists.

use crate::agents::model::fix_request::{Ask, Code, Problem, Request};
use crate::i18n::trf;

/// The request of `ask` about `code`; Fix lists `problems` (none — no request).
pub fn request(ask: Ask, code: &Code, problems: &[Problem]) -> Option<Request> {
    let mention = code.mention();
    let short = code.short();
    let request = match ask {
        Ask::Explain => Request {
            title: trf("Explain {0}", &[&short]),
            text: trf(
                "Explain what the code in {0} does and how it works.",
                &[&mention],
            ),
        },
        Ask::Fix => {
            let first = problems.first()?;
            let first_line = first.message.lines().next().unwrap_or_default();
            Request {
                title: trf("Fix: {0}", &[&shorten(first_line, 48)]),
                text: trf(
                    "Fix the problems in {0} the language server reports:\n{1}",
                    &[&mention, &problem_list(problems)],
                ),
            }
        }
        Ask::FindProblems => Request {
            title: trf("Find problems in {0}", &[&short]),
            text: trf(
                "Review the code in {0} for bugs and problems. List what you find with the lines; don't change the code yet.",
                &[&mention],
            ),
        },
        Ask::WriteTests => Request {
            title: trf("Tests for {0}", &[&short]),
            text: trf(
                "Write tests for the code in {0} in the style of the project's existing tests and run them.",
                &[&mention],
            ),
        },
        Ask::Document => Request {
            title: trf("Document {0}", &[&short]),
            text: trf(
                "Write documentation comments for the code in {0} in the style of the project.",
                &[&mention],
            ),
        },
    };
    Some(request)
}

/// "- 12:5 Error: mismatched types (rustc E0308)", one problem a line; a message of several lines
/// keeps them, indented.
fn problem_list(problems: &[Problem]) -> String {
    problems
        .iter()
        .map(|problem| {
            let message = problem.message.replace('\n', "\n  ");
            let origin = problem
                .origin
                .as_ref()
                .map(|origin| format!(" ({origin})"))
                .unwrap_or_default();
            format!(
                "- {}:{} {}: {message}{origin}",
                problem.line,
                problem.column,
                problem.severity.label()
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn shorten(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_string();
    }
    let cut: String = text.chars().take(max - 1).collect();
    format!("{}…", cut.trim_end())
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;
    use crate::agents::actions::{cli_path, path_mention, substitute_agent_name};
    use crate::editor::diagnostics::Severity;

    fn problem(line: usize, message: &str) -> Problem {
        Problem {
            line,
            column: 5,
            severity: Severity::Error,
            message: message.into(),
            origin: Some("rustc E0308".into()),
        }
    }

    #[test]
    fn requests_name_the_code_as_the_cli_reads_it() {
        let lines = Code {
            path: "src/main.rs".into(),
            lines: Some((12, 20)),
        };
        let explain = request(Ask::Explain, &lines, &[]).unwrap();
        assert_eq!(explain.title, "Explain main.rs:12–20");
        assert!(
            explain.text.contains("@src/main.rs#L12-20"),
            "{}",
            explain.text
        );

        let file = Code {
            path: "src/main.rs".into(),
            lines: None,
        };
        let tests = request(Ask::WriteTests, &file, &[]).unwrap();
        assert_eq!(tests.title, "Tests for main.rs");
        assert!(tests.text.contains("@src/main.rs "), "{}", tests.text);
    }

    #[test]
    fn fix_lists_the_problems_and_needs_one() {
        let code = Code {
            path: "src/lib.rs".into(),
            lines: Some((7, 7)),
        };
        assert_eq!(request(Ask::Fix, &code, &[]), None);
        let fix = request(
            Ask::Fix,
            &code,
            &[problem(7, "mismatched types\nexpected `u32`, found `&str`")],
        )
        .unwrap();
        assert_eq!(fix.title, "Fix: mismatched types");
        assert!(
            fix.text.ends_with(
                "- 7:5 Error: mismatched types\n  expected `u32`, found `&str` (rustc E0308)"
            ),
            "{}",
            fix.text
        );
        assert!(fix.text.contains("@src/lib.rs#L7 "), "{}", fix.text);
    }

    #[test]
    fn a_mention_is_never_glued_to_punctuation() {
        // The CLI reads `@path` up to a space: `@src/a.rs,` would name another file.
        let code = Code {
            path: "src/a.rs".into(),
            lines: Some((3, 4)),
        };
        for ask in [
            Ask::Explain,
            Ask::Fix,
            Ask::FindProblems,
            Ask::WriteTests,
            Ask::Document,
        ] {
            let text = request(ask, &code, &[problem(3, "x")]).unwrap().text;
            let after = text.split("@src/a.rs#L3-4").nth(1).unwrap();
            assert!(after.starts_with(char::is_whitespace), "{ask:?}: {text}");
        }
    }

    #[test]
    fn paths_are_relative_inside_the_project() {
        let root = Path::new("/p");
        assert_eq!(cli_path(Path::new("/p/src/a.rs"), Some(root)), "src/a.rs");
        assert_eq!(
            cli_path(Path::new("/other/b.rs"), Some(root)),
            "/other/b.rs"
        );
        assert_eq!(
            path_mention(Path::new("/p/My Notes.md"), Some(root)),
            "@\"My Notes.md\""
        );
        assert_eq!(shorten("abcdef", 4), "abc…");
    }

    #[test]
    fn substitutes_agent_placeholder_or_falls_back() {
        assert_eq!(
            substitute_agent_name("Discuss Task with {agent}", Some("Gemini")),
            "Discuss Task with Gemini"
        );
        assert_eq!(
            substitute_agent_name("Discuss Task with {agent}", None),
            "Discuss Task with an agent"
        );
        assert_eq!(
            substitute_agent_name("Plain title", Some("Claude")),
            "Plain title"
        );
    }
}
