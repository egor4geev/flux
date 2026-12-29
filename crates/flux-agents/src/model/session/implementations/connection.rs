use crate::model::session::AgentSession;
use flux_agent::AgentEvent;
use flux_base::telemetry::{AgentProvider, ErrorReason, Metric, record, record_cli_error};
use futures::StreamExt;
use gpui::{AsyncApp, Context, WeakEntity};
impl AgentSession {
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
                            observe(provider, &event);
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

fn observe(provider: AgentProvider, event: &AgentEvent) {
    match event {
        AgentEvent::Ready { .. } => record(Metric::FirstAgentConnected),
        AgentEvent::TurnFinished(turn) => {
            record(match provider {
                AgentProvider::Claude => Metric::AgentClaude,
                AgentProvider::Gemini => Metric::AgentGemini,
                AgentProvider::Codex => Metric::AgentChatgpt,
                AgentProvider::Other => Metric::AgentOther,
            });
            if turn.is_error {
                record_cli_error(
                    provider,
                    classify(turn.reason.iter().chain(turn.errors.iter())),
                )
            } else {
                record(Metric::FirstAgentTurnCompleted)
            }
        }
        AgentEvent::Exited { code, stderr } if code.is_some_and(|code| code != 0) => {
            record_cli_error(provider, classify(stderr.iter()))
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
