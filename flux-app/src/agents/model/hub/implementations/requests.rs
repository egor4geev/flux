use std::path::Path;

use flux_agent::{Answer, Pending, PendingKind, PermissionOptionKind};
use flux_plugin::claude_remote::{
    PermissionRequest, RemoteAnswer, RemoteQuestion, RemoteRequest, RequestKind,
};

use crate::agents::model::hub::relative;

/// An edit's diff in a request, at most: a phone shows the start, the chat has the rest.
const REQUEST_DIFF_LINES: usize = 40;

/// A question of the session as a plugin sees it: as its card shows it.
pub(in crate::agents::model::hub) fn remote_request(
    pending: &Pending,
    cwd: &Path,
    agent_name: &str,
) -> RemoteRequest {
    let kind = match &pending.kind {
        PendingKind::Questions(questions) => RequestKind::Questions(
            questions
                .iter()
                .map(|question| RemoteQuestion {
                    question: question.question.clone(),
                    header: question.header.clone(),
                    options: question
                        .options
                        .iter()
                        .map(|option| (option.label.clone(), option.description.clone()))
                        .collect(),
                    multi_select: question.multi_select,
                })
                .collect(),
        ),
        PendingKind::Plan { plan, .. } => RequestKind::Plan(plan.clone()),
        PendingKind::Tool | PendingKind::Edit(_) => {
            let edit = matches!(pending.kind, PendingKind::Edit(_));
            let (subject, diff) = match &pending.kind {
                PendingKind::Edit(proposal) => (
                    Some(relative(&proposal.path, cwd)),
                    proposal.proposed.as_ref().ok().map(|proposed| {
                        short_diff(
                            &crate::git::commit_panel::unified_diff(
                                &relative(&proposal.path, cwd),
                                proposal.original.as_deref().unwrap_or(""),
                                proposed,
                            ),
                            REQUEST_DIFF_LINES,
                        )
                    }),
                ),
                _ => (crate::agents::cards::tool_details(pending, cwd).0, None),
            };
            let choices = if pending.suppress_always_allow {
                Vec::new()
            } else if !pending.suggestions.is_empty() {
                pending
                    .suggestions
                    .iter()
                    .enumerate()
                    .filter_map(|(index, suggestion)| {
                        // The card's label marks code with backticks; a plugin's button is
                        // plain text.
                        crate::agents::cards::suggestion_label(suggestion, cwd, edit)
                            .map(|label| (index.to_string(), label.replace('`', "")))
                    })
                    .collect()
            } else {
                // ACP agents expose persistent allow choices via `permission_options`.
                pending
                    .permission_options
                    .iter()
                    .filter(|opt| opt.kind == PermissionOptionKind::AllowAlways)
                    .map(|opt| {
                        let name = crate::i18n::tr(&opt.name).to_string();
                        (format!("opt:{}", opt.option_id), name)
                    })
                    .collect()
            };
            RequestKind::Permission(PermissionRequest {
                title: crate::agents::cards::request_title_for(pending, agent_name),
                tool: pending.tool.clone(),
                subject,
                diff,
                choices,
            })
        }
    };
    RemoteRequest {
        id: pending.id.clone(),
        kind,
    }
}

/// A unified diff cut after `max` lines (with a line that says how many more).
fn short_diff(diff: &str, max: usize) -> String {
    let lines: Vec<&str> = diff.lines().collect();
    if lines.len() <= max {
        return diff.to_string();
    }
    let mut short = lines[..max].join("\n");
    short.push_str(&format!("\n… {} more lines\n", lines.len() - max));
    short
}

/// A plugin's answer as the card would give it.
pub(in crate::agents::model::hub) fn flux_answer(
    pending: &Pending,
    answer: RemoteAnswer,
) -> Result<Answer, String> {
    let permission = matches!(pending.kind, PendingKind::Tool | PendingKind::Edit(_));
    match (&pending.kind, answer) {
        (_, RemoteAnswer::Allow { choice }) if permission => match choice {
            None => Ok(Answer::Allow {
                remember: Vec::new(),
            }),
            Some(choice) => {
                if let Some(option_id) = choice.strip_prefix("opt:") {
                    if !pending.suppress_always_allow
                        && pending
                            .permission_options
                            .iter()
                            .any(|opt| opt.option_id == option_id)
                    {
                        return Ok(Answer::ChooseOption {
                            option_id: option_id.to_string(),
                        });
                    }
                    return Err("No such choice".into());
                }
                let suggestion = choice
                    .parse::<usize>()
                    .ok()
                    .filter(|_| !pending.suppress_always_allow)
                    .and_then(|index| pending.suggestions.get(index))
                    .ok_or_else(|| "No such choice".to_string())?;
                Ok(Answer::Allow {
                    remember: vec![suggestion.clone()],
                })
            }
        },
        (
            PendingKind::Tool | PendingKind::Edit(_) | PendingKind::Questions(_),
            RemoteAnswer::Deny { message },
        ) => Ok(crate::agents::cards::deny(&message)),
        (PendingKind::Questions(questions), RemoteAnswer::Answers(answers)) => Ok(Answer::Answers(
            questions
                .iter()
                .enumerate()
                .map(|(index, question)| {
                    let parts: Vec<&str> = answers
                        .get(index)
                        .into_iter()
                        .flatten()
                        .map(|part| part.trim())
                        .filter(|part| !part.is_empty())
                        .collect();
                    (question.question.clone(), parts.join(", "))
                })
                .collect(),
        )),
        (PendingKind::Plan { .. }, RemoteAnswer::ApprovePlan { accept_edits }) => {
            Ok(Answer::ApprovePlan { accept_edits })
        }
        (PendingKind::Plan { .. }, RemoteAnswer::KeepPlanning(feedback)) => {
            Ok(crate::agents::cards::keep_planning(&feedback))
        }
        _ => Err("The answer doesn't fit the request".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use flux_agent::session::{Question, QuestionOption};
    use serde_json::json;

    fn pending(tool: &str, kind: PendingKind, suggestions: Vec<serde_json::Value>) -> Pending {
        Pending {
            id: "r1".into(),
            tool_use_id: "t1".into(),
            tool: tool.into(),
            display_name: tool.into(),
            description: None,
            input: json!({ "command": "git push", "description": "Push" }),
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
    fn a_permission_reads_as_its_card() {
        let rule = json!({
            "type": "addRules",
            "behavior": "allow",
            "destination": "localSettings",
            "rules": [{ "toolName": "Bash", "ruleContent": "git push:*" }],
        });
        let request = remote_request(
            &pending("Bash", PendingKind::Tool, vec![rule.clone()]),
            Path::new("/p"),
            "Claude",
        );
        let RequestKind::Permission(permission) = request.kind else {
            panic!("a permission");
        };
        assert_eq!(permission.title, "Run a command?");
        assert_eq!(permission.subject.as_deref(), Some("git push"));
        assert_eq!(permission.choices.len(), 1);
        assert_eq!(permission.choices[0].0, "0");
        assert!(permission.choices[0].1.contains("git push:*"));
        // The choice goes back as the suggestion to remember.
        let answer = flux_answer(
            &pending("Bash", PendingKind::Tool, vec![rule.clone()]),
            RemoteAnswer::Allow {
                choice: Some("0".into()),
            },
        );
        assert_eq!(
            answer,
            Ok(Answer::Allow {
                remember: vec![rule]
            })
        );
    }

    #[test]
    fn answers_go_the_cards_way() {
        let tool = pending("Bash", PendingKind::Tool, Vec::new());
        assert!(
            flux_answer(
                &tool,
                RemoteAnswer::Allow {
                    choice: Some("3".into())
                }
            )
            .is_err()
        );
        // No words: Flux's own, and the turn stops — as the card's Deny.
        assert_eq!(
            flux_answer(
                &tool,
                RemoteAnswer::Deny {
                    message: String::new()
                }
            ),
            Ok(crate::agents::cards::deny(""))
        );
        let questions = PendingKind::Questions(vec![Question {
            question: "Which?".into(),
            header: "Pick".into(),
            options: vec![
                QuestionOption {
                    value: "A".into(),
                    label: "A".into(),
                    description: String::new(),
                    preview: None,
                },
                QuestionOption {
                    value: "B".into(),
                    label: "B".into(),
                    description: String::new(),
                    preview: None,
                },
            ],
            multi_select: true,
        }]);
        let asked = pending("AskUserQuestion", questions, Vec::new());
        assert_eq!(
            flux_answer(
                &asked,
                RemoteAnswer::Answers(vec![vec!["A".into(), "B".into()]])
            ),
            Ok(Answer::Answers(vec![("Which?".into(), "A, B".into())]))
        );
        let plan = pending(
            "ExitPlanMode",
            PendingKind::Plan {
                plan: "# Plan".into(),
                path: None,
            },
            Vec::new(),
        );
        assert_eq!(
            flux_answer(&plan, RemoteAnswer::ApprovePlan { accept_edits: true }),
            Ok(Answer::ApprovePlan { accept_edits: true })
        );
        assert!(flux_answer(&plan, RemoteAnswer::Allow { choice: None }).is_err());
        assert_eq!(
            remote_request(&plan, Path::new("/p"), "Claude").kind,
            RequestKind::Plan("# Plan".into())
        );
    }

    #[test]
    fn long_diffs_are_cut() {
        let diff: String = (0..50).map(|line| format!("+{line}\n")).collect();
        let short = short_diff(&diff, 10);
        assert_eq!(short.lines().count(), 11);
        assert!(short.ends_with("… 40 more lines\n"));
        assert_eq!(short_diff("+a\n", 10), "+a\n");
    }

    #[test]
    fn acp_permission_options_round_trip() {
        let mut p = pending("Bash", PendingKind::Tool, Vec::new());
        p.permission_options = vec![
            flux_agent::PermissionOption {
                option_id: "allow-once".into(),
                name: "Allow once".into(),
                kind: flux_agent::PermissionOptionKind::AllowOnce,
            },
            flux_agent::PermissionOption {
                option_id: "allow-always".into(),
                name: "Always allow".into(),
                kind: flux_agent::PermissionOptionKind::AllowAlways,
            },
        ];
        let req = remote_request(&p, Path::new("/p"), "Gemini");
        let RequestKind::Permission(perm) = req.kind else {
            panic!("expected permission");
        };
        assert!(perm.choices.iter().any(|(k, _)| k == "opt:allow-always"));
        assert_eq!(
            flux_answer(
                &p,
                RemoteAnswer::Allow {
                    choice: Some("opt:allow-always".into())
                }
            ),
            Ok(Answer::ChooseOption {
                option_id: "allow-always".into()
            })
        );
    }
}
