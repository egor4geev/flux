use flux_agent::{Entry, EntryKind, Notice, PendingKind, TurnSummary};
use gpui::{App, Entity};

use crate::model::transcript::stopped;
use crate::session::AgentSession;
use flux_base::i18n::{tr, trf};

/// Whether the session's last turn ended with an error. One that was stopped didn't fail.
pub(in crate::model::store) fn last_turn_failed(session: &Entity<AgentSession>, cx: &App) -> bool {
    last_turn_end(&session.read(cx).model().entries)
        .is_some_and(|(summary, stopped)| summary.is_error && !stopped)
}

/// Whether the session's last turn was stopped (Stop, Esc) before its end: nothing to tell about,
/// who stopped it knows.
pub fn last_turn_stopped(session: &Entity<AgentSession>, cx: &App) -> bool {
    last_turn_end(&session.read(cx).model().entries).is_some_and(|(_, stopped)| stopped)
}

/// The end of the last turn, and whether the turn was stopped: its end says so, or (an agent that
/// gives no reason) the note of the stop stands in the turn.
fn last_turn_end(entries: &[Entry]) -> Option<(&TurnSummary, bool)> {
    let end = entries
        .iter()
        .rposition(|entry| matches!(entry.kind, EntryKind::TurnEnd(_)))?;
    let EntryKind::TurnEnd(summary) = &entries[end].kind else {
        return None;
    };
    let noted = entries[..end]
        .iter()
        .rev()
        .take_while(|entry| !matches!(entry.kind, EntryKind::TurnEnd(_)))
        .any(|entry| matches!(entry.kind, EntryKind::Notice(Notice::Interrupted)));
    Some((summary, noted || stopped(summary)))
}

/// Trailing stderr lines recorded by the session's latest exit notice, if any.
pub(in crate::model::store) fn last_exit_stderr(
    session: &Entity<AgentSession>,
    cx: &App,
) -> Vec<String> {
    session
        .read(cx)
        .model()
        .entries
        .iter()
        .rev()
        .find_map(|entry| match &entry.kind {
            EntryKind::Notice(Notice::Exited { stderr, .. }) => Some(stderr.clone()),
            _ => None,
        })
        .unwrap_or_default()
}

/// What the Claude window and the guide say when Git Bash is missing (Windows).
pub fn git_bash_note() -> &'static str {
    tr(
        "On Windows, Claude Code runs its commands in Git Bash, which comes with Git for Windows. Install it from git-scm.com, then check again.",
    )
}

/// What a question for the user is, for its notification's title, with the session's agent name.
pub fn attention_title_for(agent_name: &str, kind: &PendingKind) -> String {
    match kind {
        PendingKind::Tool | PendingKind::Edit(_) => {
            trf("{0} needs your permission", &[&agent_name])
        }
        PendingKind::Questions(_) => trf("{0} asks a question", &[&agent_name]),
        PendingKind::Plan { .. } => trf("{0}'s plan is ready", &[&agent_name]),
    }
}

/// A mention of a file and its lines as the CLI reads it: `@src/main.rs`, `@src/main.rs#L12`,
/// `@src/main.rs#L12-20` (1-based, inclusive).
pub fn mention(path: &str, lines: Option<(usize, usize)>) -> String {
    match lines {
        None => format!("@{path}"),
        Some((first, last)) if first == last => format!("@{path}#L{first}"),
        Some((first, last)) => format!("@{path}#L{first}-{last}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn conversation(kinds: Vec<EntryKind>) -> Vec<Entry> {
        let entry = |(id, kind)| Entry { id, kind };
        (1..).zip(kinds).map(entry).collect()
    }

    fn end(is_error: bool, reason: Option<&str>) -> EntryKind {
        EntryKind::TurnEnd(TurnSummary {
            duration: std::time::Duration::from_secs(2),
            cost_usd: 0.,
            is_error,
            reason: reason.map(str::to_string),
            errors: Vec::new(),
            new_lsp_errors: None,
        })
    }

    /// Whether the last turn failed, and whether it was stopped.
    fn outcome(kinds: Vec<EntryKind>) -> Option<(bool, bool)> {
        let entries = conversation(kinds);
        last_turn_end(&entries).map(|(summary, stopped)| (summary.is_error && !stopped, stopped))
    }

    #[test]
    fn a_stopped_turn_is_not_a_failure() {
        let note = || EntryKind::Notice(Notice::Interrupted);
        assert_eq!(outcome(vec![]), None);
        assert_eq!(outcome(vec![end(false, None)]), Some((false, false)));
        // The agent says why, or only the note of the stop does.
        let aborted = end(true, Some("aborted_streaming"));
        assert_eq!(outcome(vec![aborted]), Some((false, true)));
        assert_eq!(outcome(vec![note(), end(true, None)]), Some((false, true)));
        // A real error after a turn that was stopped is an error.
        let later = vec![note(), end(true, None), end(true, Some("api_error"))];
        assert_eq!(outcome(later), Some((true, false)));
    }

    #[test]
    fn mentions_name_the_lines() {
        assert_eq!(mention("src/main.rs", None), "@src/main.rs");
        assert_eq!(mention("src/main.rs", Some((12, 12))), "@src/main.rs#L12");
        assert_eq!(
            mention("src/main.rs", Some((12, 20))),
            "@src/main.rs#L12-20"
        );
    }
}
