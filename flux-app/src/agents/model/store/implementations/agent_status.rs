use flux_agent::{AgentFactory, AgentSettings, AgentStatus, EntryKind, PendingKind};
use gpui::{App, Entity};

use crate::agents::model::store::{AgentRuntimeState, CliState};
use crate::agents::session::ClaudeSession;
use crate::i18n::{tr, trf};

/// Whether the session's last turn ended with an error.
pub(in crate::agents::model::store) fn last_turn_failed(
    session: &Entity<ClaudeSession>,
    cx: &App,
) -> bool {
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

/// What the Claude window and the guide say when Git Bash is missing (Windows).
pub fn git_bash_note() -> &'static str {
    tr(
        "On Windows, Claude Code runs its commands in Git Bash, which comes with Git for Windows. Install it from git-scm.com, then check again.",
    )
}

/// Probes an agent factory on a background thread and returns its full [`AgentRuntimeState`].
pub(crate) fn probe_agent(
    factory: &dyn AgentFactory,
    settings: &AgentSettings,
) -> AgentRuntimeState {
    #[cfg(feature = "scenario")]
    if std::env::var_os("FLUX_SCENARIO_CLAUDE_MISSING").is_some()
        && factory.descriptor().id.as_str() == "claude"
    {
        return AgentRuntimeState {
            cli: CliState::Missing,
            ..AgentRuntimeState::default()
        };
    }
    let status = factory.probe(settings);
    let (tier, models, modes, efforts) = match &status {
        AgentStatus::Ready {
            tier,
            models,
            modes,
            efforts,
            ..
        } => (tier.clone(), models.clone(), modes.clone(), efforts.clone()),
        _ => (None, Vec::new(), Vec::new(), Vec::new()),
    };
    AgentRuntimeState {
        cli: CliState::from_status(status),
        tier,
        models,
        modes,
        efforts,
        commands: Vec::new(),
        default_model: None,
    }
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
