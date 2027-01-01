use std::time::{Instant, SystemTime};

use flux_agent::{Pending, PendingKind, Session};

use crate::model::cards::is_run_card;
use crate::model::console::{RowState, worked_ago};
use crate::model::status::turn_stopped;
use crate::status::{self, GlanceState, Tone};
use flux_base::i18n::{tr, trf};
use flux_base::icons::IconName;

impl RowState {
    /// A session that isn't loaded: when it last worked.
    pub(crate) fn idle(last_worked: Option<SystemTime>, now: SystemTime) -> Self {
        Self {
            icon: IconName::Chat,
            text: last_worked
                .map(|at| worked_ago(at, now))
                .unwrap_or_default(),
            tone: Tone::Muted,
        }
    }

    /// A live session. `finished` — when it finished out of sight and the result isn't seen yet;
    /// `read` — its conversation is in memory: without it there is no telling "Ready" from
    /// "worked an hour ago".
    pub(crate) fn live(
        model: &Session,
        agent: &str,
        finished: Option<Instant>,
        read: bool,
        last_worked: Option<SystemTime>,
        now: SystemTime,
    ) -> Self {
        let state = status::glance(model).state;
        if state == GlanceState::Waiting
            && let Some(pending) = model.pending.first()
        {
            return Self::waiting(pending);
        }
        let phrase = status::phrase_for(model, agent, finished);
        let icon = match state {
            GlanceState::Waiting => IconName::Warning,
            GlanceState::Working | GlanceState::Starting => IconName::Clock,
            GlanceState::Failed => IconName::Error,
            GlanceState::Stopped => IconName::Stop,
            GlanceState::Idle if finished.is_some() => match turn_stopped(&model.entries) {
                true => IconName::Stop,
                false => IconName::CheckCircle,
            },
            GlanceState::Idle if phrase.text.is_empty() || !read => {
                return Self::idle(last_worked, now);
            }
            GlanceState::Idle => IconName::Chat,
        };
        Self {
            icon,
            text: phrase.text,
            tone: phrase.tone,
        }
    }

    fn waiting(pending: &Pending) -> Self {
        let (icon, text) = match &pending.kind {
            PendingKind::Questions(questions) => (
                IconName::Question,
                match questions.first() {
                    Some(question) => trf("Asks: {0}", &[&question.question]),
                    None => tr("Waiting for your answer").to_string(),
                },
            ),
            PendingKind::Plan { .. } => (
                IconName::Warning,
                tr("Waits for the plan's approval").to_string(),
            ),
            // The command stands under it.
            PendingKind::Tool if is_run_card(pending) => {
                (IconName::Warning, asks_to(pending).to_string())
            }
            PendingKind::Tool | PendingKind::Edit(_) => (
                IconName::Warning,
                trf("Asks permission: {0}", &[&permission_subject(pending)]),
            ),
        };
        Self {
            icon,
            text,
            tone: Tone::Warning,
        }
    }
}

/// "Asks to run the tests": the console's row has no room for the card's title.
fn asks_to(pending: &Pending) -> &'static str {
    match pending.tool.as_str() {
        "test_run" => tr("Asks to run tests"),
        "debug_launch" => tr("Asks to start the debugger"),
        "debug_attach" => tr("Asks to attach the debugger"),
        "debug_evaluate" => tr("Asks to evaluate an expression"),
        "debug_set_breakpoint" => tr("Asks for a breakpoint with code"),
        _ => tr("Asks to run a program"),
    }
}

/// What a permission is asked for: the command, the file, else what the agent says about it.
pub(crate) fn permission_subject(pending: &Pending) -> String {
    let field = |name: &str| pending.input.get(name).and_then(|value| value.as_str());
    if let Some(command) = field("command") {
        return crate::transcript::first_line(command);
    }
    field("file_path")
        .or_else(|| field("path"))
        .map(str::to_string)
        .or_else(|| pending.description.clone())
        .unwrap_or_else(|| pending.display_name.clone())
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::time::Duration;

    use flux_agent::{AgentId, Entry, EntryKind, Status, TurnSummary};
    use serde_json::{Value, json};

    use super::*;

    fn pending(kind: PendingKind, input: Value) -> Pending {
        Pending {
            id: "1".into(),
            tool_use_id: "call".into(),
            tool: "Bash".into(),
            display_name: "Bash".into(),
            description: None,
            input,
            kind,
            suggestions: Vec::new(),
            permission_options: Vec::new(),
            blocked_path: None,
            reason: None,
            default_to_no: false,
            suppress_always_allow: false,
            from_agent: false,
        }
    }

    fn row(model: &Session, finished: Option<Instant>, read: bool) -> RowState {
        let now = SystemTime::UNIX_EPOCH + Duration::from_secs(7200);
        let worked = Some(SystemTime::UNIX_EPOCH + Duration::from_secs(3600));
        RowState::live(model, "Claude", finished, read, worked, now)
    }

    #[test]
    fn a_waiting_row_says_what_the_agent_waits_for() {
        let mut model = Session::new(AgentId::from("claude"), PathBuf::from("/project"));
        model.status = Status::WaitingForUser;
        let mut said = |kind, input| {
            model.pending = vec![pending(kind, input)];
            let state = row(&model, None, true);
            assert_eq!(state.tone, Tone::Warning);
            state.text
        };
        assert_eq!(
            said(
                PendingKind::Tool,
                json!({ "command": "cargo update\ncargo test" })
            ),
            "Asks permission: cargo update …"
        );
        assert_eq!(
            said(PendingKind::Tool, json!({ "file_path": "src/main.rs" })),
            "Asks permission: src/main.rs"
        );
        assert_eq!(said(PendingKind::Tool, json!({})), "Asks permission: Bash");
        model.pending[0].tool = "debug_launch".into();
        assert_eq!(row(&model, None, true).text, "Asks to start the debugger");
    }

    #[test]
    fn an_idle_row_tells_the_result_until_it_is_seen_then_the_time() {
        let mut model = Session::new(AgentId::from("claude"), PathBuf::from("/project"));
        model.status = Status::Idle;
        let done = row(&model, Some(Instant::now()), true);
        assert_eq!(
            (done.icon, done.tone),
            (IconName::CheckCircle, Tone::Success)
        );
        // Not read yet: only the time is known.
        assert_eq!(row(&model, None, false).text, "1 h ago");
        // Nothing has been asked yet.
        assert_eq!(row(&model, None, true).text, "Ready");
        // The user stopped the turn: it is over, not done.
        model.entries = vec![Entry {
            id: 1,
            kind: EntryKind::TurnEnd(TurnSummary {
                duration: Duration::from_secs(2),
                cost_usd: 0.,
                is_error: true,
                reason: Some("aborted_streaming".into()),
                errors: Vec::new(),
                new_lsp_errors: None,
            }),
        }];
        let stopped = row(&model, Some(Instant::now()), true);
        assert_eq!((stopped.icon, stopped.tone), (IconName::Stop, Tone::Muted));
        assert_eq!(stopped.text, "Stopped · 2 s");
        model.status = Status::Exited { code: Some(1) };
        assert_eq!(row(&model, None, true).icon, IconName::Error);
    }
}
