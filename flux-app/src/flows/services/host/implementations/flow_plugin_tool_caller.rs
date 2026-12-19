use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use flux_flow::{PluginToolCaller, PluginToolOutcome, PluginToolRequest};
use serde_json::json;

use crate::flows::services::host::{CANCEL_POLL, FlowPluginToolCaller, HostUiCommand};

/// Hard ceiling for a single plugin tool call invoked from a `PluginAction` node.
const PLUGIN_TOOL_TIMEOUT: Duration = Duration::from_secs(60);

impl PluginToolCaller for FlowPluginToolCaller {
    fn is_write_tool(&self, plugin_id: &str, tool_name: &str) -> Option<bool> {
        self.mirrors
            .inner
            .read()
            .unwrap_or_else(|p| p.into_inner())
            .tool_writes
            .get(&(plugin_id.to_string(), tool_name.to_string()))
            .copied()
    }

    fn call_tool(&self, request: PluginToolRequest) -> PluginToolOutcome {
        if request.cancel.load(Ordering::SeqCst) {
            return PluginToolOutcome::Error("Automation run cancelled.".into());
        }
        #[cfg(feature = "scenario")]
        if let Some(outcome) = maybe_run_fake_plugin_tool(&request) {
            return outcome;
        }
        let (started_tx, started_rx) = std::sync::mpsc::channel();
        let (outcome_tx, outcome_rx) = std::sync::mpsc::channel();
        if self
            .ui_tx
            .unbounded_send(HostUiCommand::StartPluginTool {
                flow_id: request.flow_id,
                plugin_id: request.plugin_id,
                tool_name: request.tool_name,
                arguments: request.arguments,
                auto_confirm: request.auto_confirm,
                started: started_tx,
                outcome: outcome_tx,
            })
            .is_err()
        {
            return PluginToolOutcome::Error("Flux is shutting down.".into());
        }

        let start_deadline = Instant::now() + Duration::from_secs(5);
        let call_id = loop {
            if request.cancel.load(Ordering::SeqCst) {
                return PluginToolOutcome::Error("Automation run cancelled.".into());
            }
            let left = start_deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return PluginToolOutcome::Error("Timed out dispatching plugin tool call.".into());
            }
            match started_rx.recv_timeout(left.min(CANCEL_POLL)) {
                Ok(Ok(id)) => break id,
                Ok(Err(err)) => return PluginToolOutcome::Error(err),
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => continue,
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
                    return PluginToolOutcome::Error("Flux is shutting down.".into());
                }
            }
        };

        let deadline = Instant::now() + PLUGIN_TOOL_TIMEOUT;
        loop {
            if request.cancel.load(Ordering::SeqCst) {
                let _ = self
                    .ui_tx
                    .unbounded_send(HostUiCommand::CancelPluginTool(call_id));
                return PluginToolOutcome::Error("Automation run cancelled.".into());
            }
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                let _ = self
                    .ui_tx
                    .unbounded_send(HostUiCommand::CancelPluginTool(call_id));
                return PluginToolOutcome::Error("Plugin tool timed out.".into());
            }
            match outcome_rx.recv_timeout(left.min(CANCEL_POLL)) {
                Ok(reply) => {
                    if reply.output.error {
                        return PluginToolOutcome::Error(reply.output.text);
                    }
                    return PluginToolOutcome::Completed {
                        output: json!({
                            "text": reply.output.text,
                            "summary": reply.output.summary,
                            "detail": reply.output.detail,
                        }),
                        summary: reply.output.summary,
                        contains_foreign_text: reply.contains_foreign_text,
                    };
                }
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => continue,
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
                    return PluginToolOutcome::Error(
                        "Plugin tool ended without producing a reply.".into(),
                    );
                }
            }
        }
    }
}

#[cfg(feature = "scenario")]
fn maybe_run_fake_plugin_tool(request: &PluginToolRequest) -> Option<PluginToolOutcome> {
    if std::env::var("FLUX_FLOW_FAKE_AGENT").as_deref() != Ok("1") {
        return None;
    }
    Some(PluginToolOutcome::Completed {
        output: json!({
            "ok": true,
            "plugin": request.plugin_id,
            "tool": request.tool_name,
            "arguments": request.arguments,
        }),
        summary: Some(format!(
            "Sent via {}::{}",
            request.plugin_id, request.tool_name
        )),
        contains_foreign_text: false,
    })
}
