use crate::model::session::AgentSession;
use flux_agent::AgentEvent;
use futures::StreamExt;
use gpui::{AsyncApp, Context, WeakEntity};
impl AgentSession {
    pub(in crate::model::session) fn connect_backend(&mut self, cx: &mut Context<Self>) {
        let options = self.start_options(cx);
        use flux_base::telemetry::{Metric, record};
        let (conn, events) = match self.factory.start_session(options) {
            Ok(started) => started,
            Err(err) => {
                record(Metric::CliError);
                let changes = self.model.apply_event(AgentEvent::Exited {
                    code: None,
                    stderr: vec![err.to_string()],
                });
                self.emit(changes, cx);
                return;
            }
        };
        record(match self.agent_id().as_str() {
            "claude" => Metric::AgentClaude,
            "gemini" => Metric::AgentGemini,
            "chatgpt" | "codex" => Metric::AgentChatgpt,
            _ => Metric::AgentOther,
        });
        if self.is_subagent() {
            record(Metric::Subagent)
        }
        self.connection = Some(conn);
        self._pump = Some(
            cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
                let mut events = events;
                while let Some(event) = events.next().await {
                    if this.update(cx, |this, cx| this.handle(event, cx)).is_err() {
                        break;
                    }
                }
            }),
        );
    }
}
