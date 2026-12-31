use flux_agent::{Entry, EntryKind, Notice, Session, Status};

use crate::model::composer::queued_messages;
use crate::model::mailbox::{Envelope, EnvelopeKind, TurnInitiator};
use crate::model::transcript::stopped;

/// Maximum trailing stderr lines included when reporting a crashed subagent to its parent.
const MAX_EXIT_STDERR_LINES: usize = 6;

/// Formats a mailbox [`Envelope`] into the prompt text delivered to the receiving agent.
pub fn format_envelope_prompt(envelope: &Envelope) -> String {
    let label = envelope.from_label.trim();
    let label = if label.is_empty() { "agent" } else { label };
    let session_id = envelope.from_session_id.trim();
    let session_id = if session_id.is_empty() {
        "unknown"
    } else {
        session_id
    };
    let header = match envelope.kind {
        EnvelopeKind::ParentTask => {
            format!("[Task from parent agent \"{label}\" (session {session_id})]")
        }
        EnvelopeKind::ParentFollowUp => {
            format!("[Follow-up from parent agent \"{label}\" (session {session_id})]")
        }
        EnvelopeKind::SubagentReply => {
            format!("[Reply from subagent \"{label}\" (session {session_id})]")
        }
    };
    format!("{header}\n\n{}", envelope.body)
}

/// Returns the parent session ID that should receive an automatic reply for `initiator`.
///
/// Only parent-initiated turns (`TurnInitiator::Parent`) trigger an automatic reply; direct
/// user turns and replies received from subagents return `None`.
pub fn should_reply_to_parent(initiator: &TurnInitiator) -> Option<&str> {
    match initiator {
        TurnInitiator::Parent { parent_session_id } if !parent_session_id.trim().is_empty() => {
            Some(parent_session_id.as_str())
        }
        TurnInitiator::Parent { .. }
        | TurnInitiator::User
        | TurnInitiator::SubagentReply { .. } => None,
    }
}

/// Extracts the final reply body from a session's most recent turn so the parent agent always
/// receives a clear answer or diagnostic (including errors, interruptions, crashes, and empty turns).
pub fn extract_turn_reply(
    model: &Session,
    is_error: bool,
    interrupted: bool,
    agent_name: &str,
) -> String {
    let agent = if agent_name.trim().is_empty() {
        "Subagent"
    } else {
        agent_name.trim()
    };
    let turn = recent_turn_entries(&model.entries);
    let assistant_text = last_text(turn).unwrap_or_default().to_owned();
    let (turn_end_error, errors) = collect_turn_errors(turn);

    if interrupted || turn_was_interrupted(model) {
        return format_interrupted_reply(&assistant_text);
    }

    if let Some(exit_detail) = extract_exit_detail(model, turn, is_error, agent) {
        return if assistant_text.is_empty() {
            format!("{agent} exited unexpectedly: {exit_detail}")
        } else {
            format!("[{agent} exited unexpectedly: {exit_detail}]\n\n{assistant_text}")
        };
    }

    if is_error || turn_end_error || (!errors.is_empty() && assistant_text.is_empty()) {
        return format_error_reply(agent, &errors, &assistant_text);
    }

    if !assistant_text.is_empty() {
        assistant_text
    } else {
        format!("{agent} completed the turn without a text response.")
    }
}

/// Whether the most recent turn was cut short, by the agent's own record.
pub(crate) fn turn_was_interrupted(model: &Session) -> bool {
    recent_turn_entries(&model.entries)
        .iter()
        .any(|entry| matches!(entry.kind, EntryKind::Notice(Notice::Interrupted)))
}

/// Whether the most recent turn is over while a message of the user waits for its own. A turn that
/// an urgent message cut short isn't over: the work goes on after the message (`by_hand` — somebody
/// stopped the turn).
pub(crate) fn user_turn_follows(model: &Session, by_hand: bool) -> bool {
    let last_end = model
        .entries
        .iter()
        .rev()
        .find_map(|entry| match &entry.kind {
            EntryKind::TurnEnd(summary) => Some(summary),
            _ => None,
        });
    !queued_messages(&model.entries).is_empty()
        && last_end.is_some_and(|summary| by_hand || !stopped(summary))
}

/// The last message of the most recent turn, when `reply` is the turn's own text: a note about an
/// error, a stop or a crash in front of it must reach the parent in any case.
pub(crate) fn plain_answer(model: &Session, reply: &str) -> Option<usize> {
    let turn = recent_turn_entries(&model.entries);
    let last = last_text(turn)?;
    if last != reply {
        return None;
    }
    messages(&model.entries)
        .enumerate()
        .filter(|(_, (role, text, _))| *role == "assistant" && !text.trim().is_empty())
        .last()
        .map(|(index, _)| index)
}

/// One numbering scheme for the tool and the mailbox, including user messages.
pub(crate) fn messages(entries: &[Entry]) -> impl Iterator<Item = (&'static str, &str, bool)> {
    entries.iter().filter_map(|entry| match &entry.kind {
        EntryKind::User(u) if !u.cancelled => Some(("user", u.text.as_str(), false)),
        EntryKind::Text { text, streaming } => Some(("assistant", text.as_str(), *streaming)),
        _ => None,
    })
}

/// The most recent turn, from the message of the agent that asked for it: what the user wrote into
/// the chat meanwhile is a part of the turn.
fn recent_turn_entries(entries: &[Entry]) -> &[Entry] {
    let last_user = |by_agent: bool| {
        entries.iter().rposition(|entry| {
            matches!(&entry.kind, EntryKind::User(user)
                if !user.queued && !user.cancelled && (!by_agent || user.sender.is_some()))
        })
    };
    let last_user = last_user(true).or_else(|| last_user(false));
    let last_turn_end = entries
        .iter()
        .rposition(|entry| matches!(entry.kind, EntryKind::TurnEnd(_)));
    let prev_turn_end = match last_turn_end {
        Some(end) if last_user.is_none_or(|user| end > user) => entries[..end]
            .iter()
            .rposition(|entry| matches!(entry.kind, EntryKind::TurnEnd(_))),
        other => other,
    };
    let start = match (last_user, prev_turn_end) {
        (Some(user), Some(prev_end)) => user.max(prev_end) + 1,
        (Some(user), None) => user + 1,
        (None, Some(prev_end)) => prev_end + 1,
        (None, None) => 0,
    };
    &entries[start..]
}

fn last_text(turn: &[Entry]) -> Option<&str> {
    turn.iter().rev().find_map(|entry| match &entry.kind {
        EntryKind::Text { text, .. } if !text.trim().is_empty() => Some(text.trim()),
        _ => None,
    })
}

fn collect_turn_errors(turn: &[Entry]) -> (bool, String) {
    let mut turn_end_error = false;
    let mut messages: Vec<String> = Vec::new();
    for entry in turn {
        match &entry.kind {
            EntryKind::Notice(Notice::Error { text, .. }) => {
                let trimmed = text.trim();
                if !trimmed.is_empty() {
                    messages.push(trimmed.to_string());
                }
            }
            EntryKind::Notice(Notice::Blocked { country }) => {
                let msg = match country.as_deref().map(str::trim).filter(|c| !c.is_empty()) {
                    Some(code) => format!("Agent is blocked by the region check ({code})."),
                    None => "Agent is blocked by the region check.".to_string(),
                };
                messages.push(msg);
            }
            EntryKind::TurnEnd(summary) => {
                if summary.is_error {
                    turn_end_error = true;
                }
                for err in &summary.errors {
                    let trimmed = err.trim();
                    if !trimmed.is_empty() {
                        messages.push(trimmed.to_string());
                    }
                }
                if summary.is_error
                    && summary.errors.is_empty()
                    && let Some(reason) = summary.reason.as_deref()
                {
                    let trimmed = reason.trim();
                    if !trimmed.is_empty() {
                        messages.push(trimmed.to_string());
                    }
                }
            }
            _ => {}
        }
    }
    (turn_end_error, messages.join("\n"))
}

fn extract_exit_detail(
    model: &Session,
    turn: &[Entry],
    is_error: bool,
    agent: &str,
) -> Option<String> {
    let notice = turn.iter().rev().find_map(|entry| match &entry.kind {
        EntryKind::Notice(Notice::Exited { code, stderr }) => Some((*code, stderr.as_slice())),
        _ => None,
    });
    if let Some((code, stderr)) = notice {
        let lines: Vec<&str> = stderr
            .iter()
            .map(|line| line.trim())
            .filter(|line| !line.is_empty())
            .collect();
        if !lines.is_empty() {
            let tail = &lines[lines.len().saturating_sub(MAX_EXIT_STDERR_LINES)..];
            return Some(tail.join("\n"));
        }
        if let Some(code) = code
            && code != 0
        {
            return Some(format!("exit code {code}"));
        }
        if is_error || code.is_none() {
            return Some("process terminated before completing the turn".into());
        }
    }
    match model.status {
        Status::Exited { code: Some(code) } if code != 0 => Some(format!("exit code {code}")),
        Status::Exited { .. }
            if is_error && !turn.iter().any(|e| matches!(e.kind, EntryKind::TurnEnd(_))) =>
        {
            Some(format!("{agent} process exited before completing the turn"))
        }
        _ => None,
    }
}

fn format_interrupted_reply(assistant_text: &str) -> String {
    if assistant_text.is_empty() {
        "[Interrupted before completion]".into()
    } else {
        format!("[Interrupted before completion]\n\n{assistant_text}")
    }
}

fn format_error_reply(agent: &str, errors: &str, assistant_text: &str) -> String {
    match (errors.is_empty(), assistant_text.is_empty()) {
        (false, false) if errors != assistant_text => {
            format!("[Turn ended with error: {errors}]\n\n{assistant_text}")
        }
        (false, _) => format!("Subagent turn ended with error: {errors}"),
        (true, false) => format!("[Turn ended with error]\n\n{assistant_text}"),
        (true, true) => format!("{agent} turn ended with an error without a response."),
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::time::{Duration, SystemTime};

    use flux_agent::session::AgentSender;
    use flux_agent::types::MessageLifecycle;
    use flux_agent::{AgentEvent, AgentId, TurnSummary, UserInput};

    use super::*;

    fn new_session() -> Session {
        Session::new(AgentId::from("claude"), PathBuf::from("/repo"))
    }

    #[test]
    fn formats_all_three_envelope_kinds() {
        let task = Envelope {
            foreign: None,
            from_session_id: "p-1".into(),
            from_label: "Coordinator".into(),
            body: "Check parser tests".into(),
            answer: None,
            created_at: SystemTime::UNIX_EPOCH,
            kind: EnvelopeKind::ParentTask,
        };
        assert_eq!(
            format_envelope_prompt(&task),
            "[Task from parent agent \"Coordinator\" (session p-1)]\n\nCheck parser tests"
        );

        let follow_up = Envelope {
            foreign: None,
            from_session_id: "p-1".into(),
            from_label: "Coordinator".into(),
            body: "Also check Windows CI".into(),
            answer: None,
            created_at: SystemTime::UNIX_EPOCH,
            kind: EnvelopeKind::ParentFollowUp,
        };
        assert_eq!(
            format_envelope_prompt(&follow_up),
            "[Follow-up from parent agent \"Coordinator\" (session p-1)]\n\nAlso check Windows CI"
        );

        let reply = Envelope {
            foreign: None,
            from_session_id: "c-7".into(),
            from_label: "Test Runner".into(),
            body: "All 42 tests passed.".into(),
            answer: None,
            created_at: SystemTime::UNIX_EPOCH,
            kind: EnvelopeKind::SubagentReply,
        };
        assert_eq!(
            format_envelope_prompt(&reply),
            "[Reply from subagent \"Test Runner\" (session c-7)]\n\nAll 42 tests passed."
        );
    }

    #[test]
    fn should_reply_to_parent_only_for_non_empty_parent_initiator() {
        assert_eq!(
            should_reply_to_parent(&TurnInitiator::Parent {
                parent_session_id: "p-1".into()
            }),
            Some("p-1")
        );
        assert_eq!(
            should_reply_to_parent(&TurnInitiator::Parent {
                parent_session_id: "   ".into()
            }),
            None
        );
        assert_eq!(should_reply_to_parent(&TurnInitiator::User), None);
        assert_eq!(
            should_reply_to_parent(&TurnInitiator::SubagentReply {
                child_session_id: "c-1".into()
            }),
            None
        );
    }

    #[test]
    fn extracts_only_the_final_block_of_the_most_recent_turn() {
        let mut session = new_session();
        // Turn 1 (should be ignored).
        session.push_user(
            None,
            &UserInput {
                text: "First task".into(),
                ..UserInput::default()
            },
        );
        session.apply_event(AgentEvent::TextCommit {
            text: "Old answer".into(),
            parent: None,
        });
        session.apply_event(AgentEvent::TurnFinished(TurnSummary {
            duration: Duration::from_secs(1),
            cost_usd: 0.0,
            is_error: false,
            reason: None,
            errors: Vec::new(),
            new_lsp_errors: None,
        }));

        // Turn 2 with two text blocks.
        session.push_user(
            None,
            &UserInput {
                text: "Second task".into(),
                ..UserInput::default()
            },
        );
        session.apply_event(AgentEvent::TextCommit {
            text: "  Part one. ".into(),
            parent: None,
        });
        session.apply_event(AgentEvent::TextCommit {
            text: "Part two.".into(),
            parent: None,
        });
        session.apply_event(AgentEvent::TurnFinished(TurnSummary {
            duration: Duration::from_secs(2),
            cost_usd: 0.0,
            is_error: false,
            reason: None,
            errors: Vec::new(),
            new_lsp_errors: None,
        }));

        assert_eq!(
            extract_turn_reply(&session, false, false, "Claude"),
            "Part two."
        );
    }

    fn says(session: &mut Session, text: &str) {
        session.apply_event(AgentEvent::TextCommit {
            text: text.into(),
            parent: None,
        });
    }

    fn ends(session: &mut Session, reason: &str) {
        session.apply_event(AgentEvent::TurnFinished(TurnSummary {
            duration: Duration::from_secs(1),
            cost_usd: 0.0,
            is_error: false,
            reason: Some(reason.into()),
            errors: Vec::new(),
            new_lsp_errors: None,
        }));
    }

    /// A subagent at its parent's task, with a message the user has just written into its chat.
    fn note_during_a_task(said: &str) -> Session {
        let mut session = new_session();
        let input = |text: &str| UserInput {
            text: text.into(),
            ..UserInput::default()
        };
        let parent = AgentSender::Parent("Coordinator".into());
        session.push_user_from(
            Some("task".into()),
            &input("Check the parser"),
            Some(parent),
        );
        says(&mut session, said);
        session.push_user(Some("note".into()), &input("And the tables"));
        session
    }

    fn note_starts(session: &mut Session) {
        session.apply_event(AgentEvent::UserLifecycle {
            uuid: "note".into(),
            state: MessageLifecycle::Started,
        });
    }

    #[test]
    fn a_message_that_joins_the_parents_turn_is_a_part_of_it() {
        let mut session = note_during_a_task("The parser is fine.");
        note_starts(&mut session);
        says(&mut session, "So are the tables.");
        ends(&mut session, "completed");
        assert!(!user_turn_follows(&session, false));
        assert_eq!(
            extract_turn_reply(&session, false, false, "Gemini"),
            "So are the tables."
        );
    }

    #[test]
    fn a_message_that_waits_for_its_own_turn_takes_nothing_from_the_parent() {
        let mut session = note_during_a_task("The parser is fine.");
        assert!(!user_turn_follows(&session, false));
        ends(&mut session, "completed");
        assert!(user_turn_follows(&session, false));
        let reply = extract_turn_reply(&session, false, false, "Claude");
        assert_eq!(reply, "The parser is fine.");
        assert_eq!(plain_answer(&session, &reply), Some(1));
        note_starts(&mut session);
        assert!(!user_turn_follows(&session, false));
    }

    #[test]
    fn a_turn_cut_short_by_an_urgent_message_is_answered_after_it() {
        let mut session = note_during_a_task("Reading the");
        ends(&mut session, "aborted_streaming");
        assert!(!user_turn_follows(&session, false));
        // Stopped by hand, it is over.
        assert!(user_turn_follows(&session, true));
        note_starts(&mut session);
        says(&mut session, "Both are fine.");
        ends(&mut session, "completed");
        assert_eq!(
            extract_turn_reply(&session, false, false, "Claude"),
            "Both are fine."
        );
    }

    #[test]
    fn extracts_error_turn_with_notice_and_summary_errors() {
        let mut session = new_session();
        session.push_user(
            None,
            &UserInput {
                text: "Run check".into(),
                ..UserInput::default()
            },
        );
        session.apply_event(AgentEvent::Notice(Notice::Error {
            kind: "api".into(),
            text: "Rate limit exceeded".into(),
        }));
        session.apply_event(AgentEvent::TurnFinished(TurnSummary {
            duration: Duration::from_secs(1),
            cost_usd: 0.0,
            is_error: true,
            reason: None,
            errors: Vec::new(),
            new_lsp_errors: None,
        }));

        assert_eq!(
            extract_turn_reply(&session, true, false, "Claude"),
            "Subagent turn ended with error: Rate limit exceeded"
        );

        // Error turn with both partial text and error detail.
        let mut with_text = new_session();
        with_text.push_user(
            None,
            &UserInput {
                text: "Analyze".into(),
                ..UserInput::default()
            },
        );
        with_text.apply_event(AgentEvent::TextCommit {
            text: "Checked module A.".into(),
            parent: None,
        });
        with_text.apply_event(AgentEvent::TurnFinished(TurnSummary {
            duration: Duration::from_secs(1),
            cost_usd: 0.0,
            is_error: true,
            reason: None,
            errors: vec!["upstream timeout".into()],
            new_lsp_errors: None,
        }));
        assert_eq!(
            extract_turn_reply(&with_text, true, false, "Claude"),
            "[Turn ended with error: upstream timeout]\n\nChecked module A."
        );
    }

    #[test]
    fn extracts_interrupted_turn_with_and_without_partial_text() {
        let mut empty_interrupt = new_session();
        empty_interrupt.push_user(
            None,
            &UserInput {
                text: "Long task".into(),
                ..UserInput::default()
            },
        );
        empty_interrupt.apply_event(AgentEvent::Interrupted);
        assert_eq!(
            extract_turn_reply(&empty_interrupt, false, true, "Gemini"),
            "[Interrupted before completion]"
        );

        let mut partial_interrupt = new_session();
        partial_interrupt.push_user(
            None,
            &UserInput {
                text: "Long task".into(),
                ..UserInput::default()
            },
        );
        partial_interrupt.apply_event(AgentEvent::TextCommit {
            text: "Partial findings so far.".into(),
            parent: None,
        });
        assert_eq!(
            extract_turn_reply(&partial_interrupt, false, true, "Gemini"),
            "[Interrupted before completion]\n\nPartial findings so far."
        );
    }

    #[test]
    fn only_a_turn_that_ended_well_has_an_answer_to_compare() {
        let task = UserInput {
            text: "Check the parser".into(),
            ..UserInput::default()
        };
        let mut session = new_session();
        session.push_user(None, &task);
        for text in ["Reading the code.", "All 42 tests passed.\n"] {
            session.apply_event(AgentEvent::TextCommit {
                text: text.into(),
                parent: None,
            });
        }
        let reply = extract_turn_reply(&session, false, false, "Claude");
        assert!(!turn_was_interrupted(&session));
        assert_eq!(plain_answer(&session, &reply), Some(2));

        // The parent has to learn about a stop, whatever it has read before.
        session.apply_event(AgentEvent::Interrupted);
        let reply = extract_turn_reply(&session, false, false, "Claude");
        assert!(turn_was_interrupted(&session));
        assert_eq!(plain_answer(&session, &reply), None);
    }

    #[test]
    fn extracts_process_crash_with_stderr_or_exit_code() {
        let mut with_stderr = new_session();
        with_stderr.push_user(
            None,
            &UserInput {
                text: "Work".into(),
                ..UserInput::default()
            },
        );
        with_stderr.apply_event(AgentEvent::Exited {
            code: Some(137),
            stderr: vec!["fatal: out of memory".into()],
        });
        assert_eq!(
            extract_turn_reply(&with_stderr, true, false, "Claude"),
            "Claude exited unexpectedly: fatal: out of memory"
        );

        let mut code_only = new_session();
        code_only.push_user(
            None,
            &UserInput {
                text: "Work".into(),
                ..UserInput::default()
            },
        );
        code_only.apply_event(AgentEvent::Exited {
            code: Some(2),
            stderr: Vec::new(),
        });
        assert_eq!(
            extract_turn_reply(&code_only, true, false, "ChatGPT"),
            "ChatGPT exited unexpectedly: exit code 2"
        );
    }

    #[test]
    fn empty_response_fallback_never_returns_empty_string() {
        let mut session = new_session();
        session.push_user(
            None,
            &UserInput {
                text: "Touch nothing".into(),
                ..UserInput::default()
            },
        );
        session.apply_event(AgentEvent::TurnFinished(TurnSummary {
            duration: Duration::from_secs(1),
            cost_usd: 0.0,
            is_error: false,
            reason: None,
            errors: Vec::new(),
            new_lsp_errors: None,
        }));
        assert_eq!(
            extract_turn_reply(&session, false, false, "Claude"),
            "Claude completed the turn without a text response."
        );
    }

    #[test]
    fn previous_turn_error_does_not_bleed_into_clean_follow_up_turn() {
        let mut session = new_session();
        session.push_user(
            None,
            &UserInput {
                text: "Failing first turn".into(),
                ..UserInput::default()
            },
        );
        session.apply_event(AgentEvent::TurnFinished(TurnSummary {
            duration: Duration::from_secs(1),
            cost_usd: 0.0,
            is_error: true,
            reason: Some("rate limit".into()),
            errors: vec!["rate limit".into()],
            new_lsp_errors: None,
        }));

        session.push_user(
            None,
            &UserInput {
                text: "Clean second turn".into(),
                ..UserInput::default()
            },
        );
        session.apply_event(AgentEvent::TextCommit {
            text: "Succeeded cleanly.".into(),
            parent: None,
        });
        assert_eq!(
            extract_turn_reply(&session, false, false, "Claude"),
            "Succeeded cleanly."
        );
    }

    #[test]
    fn extracts_region_blocked_notice_as_error_reply() {
        let mut session = new_session();
        session.push_user(
            None,
            &UserInput {
                text: "Blocked turn".into(),
                ..UserInput::default()
            },
        );
        session.apply_event(AgentEvent::Notice(Notice::Blocked {
            country: Some("RU".into()),
        }));
        assert_eq!(
            extract_turn_reply(&session, true, false, "Claude"),
            "Subagent turn ended with error: Agent is blocked by the region check (RU)."
        );
    }
}
