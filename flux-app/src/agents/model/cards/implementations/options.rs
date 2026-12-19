use std::path::Path;

use flux_agent::session::{Pending, PendingKind};
use serde_json::Value;

use crate::agents::model::cards::{Choice, Row, compact_preview};
use crate::i18n::{tr, trf};

/// The rows of a permission, an edit or a plan card (Claude's questions have their options).
pub(in crate::agents) fn rows(pending: &Pending, cwd: &Path) -> Vec<Row> {
    let edit = matches!(pending.kind, PendingKind::Edit(_));
    match &pending.kind {
        PendingKind::Plan { .. } => vec![
            Row {
                label: tr("Approve").into(),
                choice: Choice::Approve {
                    accept_edits: false,
                },
                hint: Some("↵"),
            },
            Row {
                label: tr("Approve, and accept edits").into(),
                choice: Choice::Approve { accept_edits: true },
                hint: None,
            },
            Row {
                label: tr("Keep Planning…").into(),
                choice: Choice::KeepPlanning,
                hint: Some("Esc"),
            },
        ],
        PendingKind::Questions(_) => Vec::new(),
        PendingKind::Tool | PendingKind::Edit(_) => {
            let mut rows = vec![Row {
                label: if edit { tr("Accept") } else { tr("Allow") }.into(),
                choice: Choice::Allow {
                    remember: Vec::new(),
                },
                hint: Some(if pending.default_to_no { "" } else { "↵" }).filter(|h| !h.is_empty()),
            }];
            if !pending.suppress_always_allow {
                for suggestion in &pending.suggestions {
                    if let Some(label) = suggestion_label(suggestion, cwd, edit) {
                        rows.push(Row {
                            label,
                            choice: Choice::Allow {
                                remember: vec![suggestion.clone()],
                            },
                            hint: None,
                        });
                    }
                }
            }
            rows.push(Row {
                label: if edit { tr("Reject…") } else { tr("Deny…") }.into(),
                choice: Choice::Deny,
                hint: Some("Esc"),
            });
            rows
        }
    }
}

/// A "don't ask again" suggestion of the CLI (a `PermissionUpdate`) as a row: "Allow, and don't
/// ask again for `touch:*` in this project". `None` — a kind the card doesn't offer.
pub(crate) fn suggestion_label(suggestion: &Value, cwd: &Path, edit: bool) -> Option<String> {
    let place = |destination: &str| -> String {
        match destination {
            "session" => tr("in this session").into(),
            "localSettings" => tr("in this project").into(),
            "projectSettings" => tr("in this project, for everyone").into(),
            "userSettings" => tr("in all projects").into(),
            _ => String::new(),
        }
    };
    let destination = suggestion["destination"].as_str().unwrap_or("session");
    let label = match suggestion["type"].as_str()? {
        "setMode" => match suggestion["mode"].as_str()? {
            "acceptEdits" if edit => tr("Accept all edits in this session").to_string(),
            "acceptEdits" => tr("Allow, and accept edits in this session").to_string(),
            "plan" => tr("Allow, and switch to plan mode").to_string(),
            "bypassPermissions" => tr("Allow, and stop asking in this session").to_string(),
            _ => return None,
        },
        "addRules" if suggestion["behavior"].as_str() == Some("allow") => {
            let rules: Vec<String> = suggestion["rules"]
                .as_array()?
                .iter()
                .filter_map(|rule| rule_label(rule, cwd))
                .collect();
            if rules.is_empty() {
                return None;
            }
            let template = if edit {
                "Accept, and don't ask again for {0} {1}"
            } else {
                "Allow, and don't ask again for {0} {1}"
            };
            trf(template, &[&rules.join(", "), &place(destination)])
                .trim_end()
                .to_string()
        }
        "addDirectories" => {
            let dirs: Vec<String> = suggestion["directories"]
                .as_array()?
                .iter()
                .filter_map(|dir| {
                    Some(match short_path(dir.as_str()?, cwd).as_str() {
                        "." => tr("the project folder").to_string(),
                        path => format!("`{path}`"),
                    })
                })
                .collect();
            if dirs.is_empty() {
                return None;
            }
            trf(
                "Allow, and allow access to {0} {1}",
                &[&dirs.join(", "), &place(destination)],
            )
            .trim_end()
            .to_string()
        }
        _ => return None,
    };
    Some(label)
}

/// A permission rule as words: "`npm test`", "fetches from example.com", "reading `/tmp/**`".
fn rule_label(rule: &Value, cwd: &Path) -> Option<String> {
    let tool = rule["toolName"].as_str()?;
    let content = rule["ruleContent"]
        .as_str()
        .filter(|content| !content.is_empty());
    Some(match (tool, content) {
        ("Bash" | "run_command", Some(command)) => format!("`{}`", compact_preview(command)),
        ("WebFetch", Some(content)) => {
            let domain = content.strip_prefix("domain:").unwrap_or(content);
            trf("fetches from {0}", &[&domain])
        }
        ("WebFetch", None) => tr("web pages").to_string(),
        ("WebSearch", _) => tr("web searches").to_string(),
        ("Read" | "Glob" | "Grep", Some(path)) => {
            trf("reading {0}", &[&format!("`{}`", rule_path(path, cwd))])
        }
        ("Edit" | "Write" | "MultiEdit", Some(path)) => {
            trf("edits of {0}", &[&format!("`{}`", rule_path(path, cwd))])
        }
        (tool, None) => match tool
            .strip_prefix("mcp__")
            .and_then(|rest| rest.split_once("__"))
        {
            Some((server, name)) => format!("`{name}` ({server})"),
            None => format!("`{tool}`"),
        },
        (tool, Some(content)) => format!("`{tool}({content})`"),
    })
}

/// A rule's path: `//abs/dir/**` is an absolute path in the CLI's rules.
fn rule_path(path: &str, cwd: &Path) -> String {
    let path = path
        .strip_prefix('/')
        .filter(|rest| rest.starts_with('/'))
        .unwrap_or(path);
    short_path(path, cwd)
}

/// A path for a label: relative to the project, or with `~` for the home folder.
pub(crate) fn short_path(path: &str, cwd: &Path) -> String {
    if let Ok(relative) = Path::new(path).strip_prefix(cwd)
        && !cwd.as_os_str().is_empty()
    {
        let relative = relative.to_string_lossy();
        return if relative.is_empty() {
            ".".to_string()
        } else {
            relative.into_owned()
        };
    }
    let home = flux_platform::paths::home().map(|home| home.to_string_lossy().into_owned());
    match home {
        Some(home) if !home.is_empty() && path.starts_with(&home) => {
            format!("~{}", &path[home.len()..])
        }
        _ => path.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agents::model::cards::{new_card, space_toggles};
    use flux_agent::session::Question;
    use serde_json::json;

    #[test]
    fn command_title_matches_the_tool_question() {
        let request = pending("Bash", PendingKind::Tool, vec![]);
        assert_eq!(
            crate::agents::model::cards::request_title_for(&request, "Claude"),
            tr("Run a command?")
        );
    }

    fn pending(tool: &str, kind: PendingKind, suggestions: Vec<Value>) -> Pending {
        Pending {
            id: "r1".into(),
            tool_use_id: "t1".into(),
            tool: tool.into(),
            display_name: tool.into(),
            description: None,
            input: json!({}),
            kind,
            suggestions,
            permission_options: Vec::new(),
            blocked_path: None,
            reason: None,
            default_to_no: false,
            suppress_always_allow: false,
            from_agent: false,
        }
    }

    #[test]
    fn suggestions_read_as_sentences() {
        let cwd = Path::new("/p");
        let rule = json!({"type": "addRules", "rules": [{"toolName": "Bash", "ruleContent": "touch:*"}],
                          "behavior": "allow", "destination": "localSettings"});
        assert_eq!(
            suggestion_label(&rule, cwd, false).unwrap(),
            "Allow, and don't ask again for `touch:*` in this project"
        );
        let mode = json!({"type": "setMode", "mode": "acceptEdits", "destination": "session"});
        assert_eq!(
            suggestion_label(&mode, cwd, true).unwrap(),
            "Accept all edits in this session"
        );
        assert_eq!(
            suggestion_label(&mode, cwd, false).unwrap(),
            "Allow, and accept edits in this session"
        );
        let fetch = json!({"type": "addRules", "rules": [{"toolName": "WebFetch", "ruleContent": "domain:example.com"}],
                           "behavior": "allow", "destination": "localSettings"});
        assert_eq!(
            suggestion_label(&fetch, cwd, false).unwrap(),
            "Allow, and don't ask again for fetches from example.com in this project"
        );
        let read = json!({"type": "addRules", "rules": [{"toolName": "Read", "ruleContent": "//tmp/data/**"}],
                          "behavior": "allow", "destination": "session"});
        assert_eq!(
            suggestion_label(&read, cwd, false).unwrap(),
            "Allow, and don't ask again for reading `/tmp/data/**` in this session"
        );
        let dirs =
            json!({"type": "addDirectories", "directories": ["/p/sub"], "destination": "session"});
        assert_eq!(
            suggestion_label(&dirs, cwd, false).unwrap(),
            "Allow, and allow access to `sub` in this session"
        );
        let deny = json!({"type": "addRules", "rules": [{"toolName": "Bash"}], "behavior": "deny", "destination": "session"});
        assert_eq!(suggestion_label(&deny, cwd, false), None);
    }

    #[test]
    fn permission_rows_end_with_deny() {
        let suggestion =
            json!({"type": "setMode", "mode": "acceptEdits", "destination": "session"});
        let rows = rows(
            &pending("Bash", PendingKind::Tool, vec![suggestion.clone()]),
            Path::new("/p"),
        );
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[0].choice, Choice::Allow { remember: vec![] });
        assert_eq!(
            rows[1].choice,
            Choice::Allow {
                remember: vec![suggestion.clone()]
            }
        );
        assert_eq!(rows[2].choice, Choice::Deny);
        let mut hidden = pending("Bash", PendingKind::Tool, vec![suggestion]);
        hidden.suppress_always_allow = true;
        assert_eq!(rows_len(&hidden), 2);
        let plan = pending(
            "ExitPlanMode",
            PendingKind::Plan {
                plan: "x".into(),
                path: None,
            },
            vec![],
        );
        assert_eq!(rows_len(&plan), 3);
    }

    fn rows_len(pending: &Pending) -> usize {
        rows(pending, Path::new("/p")).len()
    }

    #[test]
    fn a_default_no_card_starts_on_deny() {
        let mut card = pending("Bash", PendingKind::Tool, vec![]);
        card.default_to_no = true;
        assert_eq!(new_card(&card).highlighted, 1);
    }

    #[test]
    fn space_ticks_only_questions_with_several_answers() {
        let question = |multi_select: bool| Question {
            question: "?".into(),
            header: String::new(),
            options: Vec::new(),
            multi_select,
        };
        let questions = pending(
            "AskUserQuestion",
            PendingKind::Questions(vec![question(false), question(true)]),
            Vec::new(),
        );
        assert!(!space_toggles(&questions, 0));
        assert!(space_toggles(&questions, 1));
        assert!(
            space_toggles(&questions, 5),
            "past the last: the last question"
        );
        assert!(!space_toggles(
            &pending("Bash", PendingKind::Tool, Vec::new()),
            0
        ));
        let plan = PendingKind::Plan {
            plan: "Plan".into(),
            path: None,
        };
        assert!(!space_toggles(
            &pending("ExitPlanMode", plan, Vec::new()),
            0
        ));
    }

    #[test]
    fn paths_are_short() {
        assert_eq!(short_path("/p/src/main.rs", Path::new("/p")), "src/main.rs");
        assert_eq!(rule_path("//tmp/x/**", Path::new("/p")), "/tmp/x/**");
        assert_eq!(rule_path("src/**", Path::new("/p")), "src/**");
    }
}
