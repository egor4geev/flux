use crate::model::session::{AgentPrompt, AgentSession, of_the_user};
use flux_agent::{AgentEvent, UserInput};
use flux_base::telemetry::{AgentProvider, ErrorReason, Metric, record, record_cli_error};
use futures::StreamExt;
use gpui::{AsyncApp, Context, WeakEntity};
impl AgentSession {
    /// The next process goes on with the saved conversation, if there is one.
    pub(in crate::model::session) fn resume_saved(&mut self) {
        if let Some(id) = self.model.info.session_id.clone() {
            self.options.session_id = Some(id);
            self.options.resume = true;
        }
    }

    /// Sends messages that waited together, in order, starting the agent first if it has to. One
    /// that doesn't start gives them back together too: sent one by one, each would go into the
    /// field in front of the one before it.
    pub(in crate::model::session) fn start_and_send(
        &mut self,
        waited: Vec<(UserInput, Option<AgentPrompt>)>,
        cx: &mut Context<Self>,
    ) {
        self.ensure_started(cx);
        // A start that is only put off takes the messages along: they wait where it does.
        let put_off = self.region_wait.start || self.history.start || self.holds_sends();
        if self.connection.is_none() && !put_off {
            if !waited.is_empty() {
                self.give_back(of_the_user(waited), cx);
            }
            return;
        }
        for (input, prompt) in waited {
            self.send_inner_as(input, prompt, cx);
        }
    }

    pub(in crate::model::session) fn connect_backend(&mut self, cx: &mut Context<Self>) {
        let options = self.start_options(cx);
        let provider = match self.agent_id().as_str() {
            "claude" => AgentProvider::Claude,
            "gemini" | "agy" => AgentProvider::Gemini,
            "chatgpt" | "codex" => AgentProvider::Codex,
            _ => AgentProvider::Other,
        };

        let (conn, events) = match self.factory.start_session(options) {
            Ok(started) => started,
            Err(err) => {
                record_cli_error(provider, ErrorReason::SpawnFailed);
                let changes = self.model.apply_event(AgentEvent::Exited {
                    code: None,
                    stderr: vec![err.to_string()],
                });
                self.emit(changes, cx);
                return;
            }
        };
        if self.is_subagent() {
            record(Metric::Subagent)
        }
        self.connection = Some(conn);
        self._pump = Some(
            cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
                let mut events = events;
                while let Some(event) = events.next().await {
                    if this
                        .update(cx, |this, cx| {
                            let expected = this.restart.is_some();
                            let stopping = this.stops_or_stopped();
                            observe(provider, &event, expected, stopping, record, |reason| {
                                record_cli_error(provider, reason)
                            });
                            this.handle(event, cx)
                        })
                        .is_err()
                    {
                        break;
                    }
                }
            }),
        );
    }
}

/// `stopping` — the user pressed Stop: a turn that fails or a process that exits because of it is
/// no fault of the agent.
fn observe(
    provider: AgentProvider,
    event: &AgentEvent,
    restarting: bool,
    stopping: bool,
    mut record: impl FnMut(Metric),
    mut error: impl FnMut(ErrorReason),
) {
    if restarting {
        return;
    }
    match event {
        AgentEvent::TurnFinished(turn)
            if turn
                .reason
                .as_deref()
                .is_some_and(|r| r.starts_with("aborted"))
                || stopping && turn.is_error => {}
        AgentEvent::Ready { .. } => record(Metric::FirstAgentConnected),
        AgentEvent::TurnFinished(turn) => {
            record(match provider {
                AgentProvider::Claude => Metric::AgentClaude,
                AgentProvider::Gemini => Metric::AgentGemini,
                AgentProvider::Codex => Metric::AgentChatgpt,
                AgentProvider::Other => Metric::AgentOther,
            });
            if turn.is_error {
                error(classify(turn.reason.iter().chain(turn.errors.iter())))
            } else {
                record(Metric::FirstAgentTurnCompleted)
            }
        }
        AgentEvent::Exited { code, stderr } if !stopping && code.is_some_and(|code| code != 0) => {
            error(classify(stderr.iter()))
        }
        _ => {}
    }
}
fn classify<'a>(lines: impl Iterator<Item = &'a String>) -> ErrorReason {
    for line in lines.take(32) {
        let text = line
            .chars()
            .take(512)
            .collect::<String>()
            .to_ascii_lowercase();
        let has = |words: &[&str]| words.iter().any(|w| text.contains(w));
        if has(&[
            "401",
            "auth_expired",
            "unauthorized",
            "sign in",
            "not logged",
            "token expired",
            "authentication",
        ]) {
            return ErrorReason::AuthExpired;
        }
        if has(&["429", "rate_limit", "rate limit", "quota"]) {
            return ErrorReason::RateLimit;
        }
        if has(&["region", "unsupported country", "location is not supported"]) {
            return ErrorReason::RegionBlocked;
        }
        if has(&["timeout", "timed out"]) {
            return ErrorReason::NetworkTimeout;
        }
        if has(&["spawn", "executable not found"]) {
            return ErrorReason::SpawnFailed;
        }
    }
    ErrorReason::ProtocolError
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};
    fn observed(
        provider: AgentProvider,
        event: &AgentEvent,
        restarting: bool,
    ) -> (Vec<Metric>, Vec<ErrorReason>) {
        observed_while(provider, event, restarting, false)
    }

    fn observed_while(
        provider: AgentProvider,
        event: &AgentEvent,
        restarting: bool,
        stopping: bool,
    ) -> (Vec<Metric>, Vec<ErrorReason>) {
        let mut metrics = vec![];
        let mut errors = vec![];
        observe(
            provider,
            event,
            restarting,
            stopping,
            |m| metrics.push(m),
            |e| errors.push(e),
        );
        (metrics, errors)
    }

    #[test]
    fn claude_aborted_results_are_silent() -> serde_json::Result<()> {
        let mut reasons = vec![];
        let mut actual = vec![];
        for data in [
            include_str!("../../../../../flux-claude/tests/fixtures/f_interrupt.jsonl"),
            include_str!(
                "../../../../../flux-claude/tests/fixtures/f2_interrupt_pending_permission.jsonl"
            ),
        ] {
            for line in data.lines() {
                let r: Value = serde_json::from_str(line)?;
                if r["type"] != "result" || r["is_error"] != true {
                    continue;
                }
                let reason = r["terminal_reason"].as_str().unwrap_or_default();
                reasons.push(reason.to_owned());
                let turn = flux_agent::TurnSummary {
                    duration: Default::default(),
                    cost_usd: 0.,
                    is_error: true,
                    reason: Some(reason.into()),
                    errors: vec![],
                    new_lsp_errors: None,
                };
                actual.push(observed(
                    AgentProvider::Claude,
                    &AgentEvent::TurnFinished(turn),
                    false,
                ));
            }
        }
        assert_eq!(reasons, ["aborted_streaming", "aborted_tools"]);
        assert_eq!(actual, vec![Default::default(); 2]);
        Ok(())
    }

    #[test]
    fn codex_interrupted_is_silent() {
        let events = flux_codex::CodexTranslator::new().translate_notification(
            "turn/completed",
            &json!({"turn":{"id":"1","status":"interrupted"}}),
        );
        assert!(
            events
                .iter()
                .any(|e| matches!(e, AgentEvent::TurnFinished(_)))
        );
        for e in events {
            assert_eq!(
                observed(AgentProvider::Codex, &e, false),
                Default::default()
            );
        }
    }

    #[test]
    fn intentional_restart_is_silent() {
        let e = AgentEvent::Exited {
            code: Some(1),
            stderr: vec![],
        };
        assert_eq!(
            observed(AgentProvider::Claude, &e, false).1,
            [ErrorReason::ProtocolError]
        );
        assert_eq!(
            observed(AgentProvider::Claude, &e, true),
            Default::default()
        );
    }

    #[test]
    fn a_failure_after_stop_is_silent() {
        let turn = |is_error| {
            AgentEvent::TurnFinished(flux_agent::TurnSummary {
                duration: Default::default(),
                cost_usd: 0.,
                is_error,
                reason: Some("error".into()),
                errors: vec!["ACP process closed before finishing the turn".into()],
                new_lsp_errors: None,
            })
        };
        let exit = AgentEvent::Exited {
            code: Some(137),
            stderr: vec!["killed".into()],
        };
        for event in [turn(true), exit] {
            let silent = observed_while(AgentProvider::Gemini, &event, false, true);
            assert_eq!(silent, Default::default());
            assert_eq!(observed(AgentProvider::Gemini, &event, false).1.len(), 1);
        }
        // A turn that ended well in spite of Stop is a turn like any other.
        let (metrics, errors) = observed_while(AgentProvider::Gemini, &turn(false), false, true);
        assert_eq!((metrics.len(), errors.len()), (2, 0));
    }

    #[test]
    fn failed_turn_still_counts() {
        let e = AgentEvent::TurnFinished(flux_agent::TurnSummary {
            duration: Default::default(),
            cost_usd: 0.,
            is_error: true,
            reason: Some("rate_limit".into()),
            errors: vec![],
            new_lsp_errors: None,
        });
        assert_eq!(
            observed(AgentProvider::Claude, &e, false),
            (vec![Metric::AgentClaude], vec![ErrorReason::RateLimit])
        );
    }
}
