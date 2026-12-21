use flux_agent::{EntryKind, Notice, PendingKind};
use gpui::{App, Entity};

use crate::session::AgentSession;
use flux_base::i18n::{tr, trf};

/// Whether the session's last turn ended with an error.
pub(in crate::model::store) fn last_turn_failed(session: &Entity<AgentSession>, cx: &App) -> bool {
    session
        .read(cx)
        .model()
        .entries
        .iter()
        .rev()
        .find_map(|entry| match &entry.kind {
            EntryKind::TurnEnd(summary) => Some(summary.is_error),
            _ => None,
        })
        .unwrap_or(false)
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
