use std::path::Path;
use std::time::Duration;

use crate::api::{ApprovalRefusal, CallEnd};
use crate::model::session::{AgentSession, SessionEvent, SessionOrigin};
use crate::model::tools::runs_in_window;
use flux_agent::{Answer, EntryKind, ToolOutput, ToolState};
use gpui::Context;

/// How long an edit hook waits for LSP diagnostics before answering without them.
const EDIT_HOOK_WAIT: Duration = Duration::from_secs(4);

impl AgentSession {
    /// The window ran a Flux tool the agent called ([`SessionEvent::ToolCall`]).
    pub fn answer_tool(&mut self, request: &str, output: ToolOutput, cx: &mut Context<Self>) {
        self.note_text_of_answer(request, &output, cx);
        self.forget_step(request);
        if let Some(conn) = &self.connection {
            let _ = conn.answer_tool(request, output);
        }
    }

    pub(in crate::model::session) fn handle_mcp(
        &mut self,
        request_id: &str,
        tool: &str,
        arguments: &serde_json::Value,
        tool_use_id: Option<&str>,
        cx: &mut Context<Self>,
    ) {
        if tool == crate::model::tools::REMOTE_PHOTO {
            if let Err(error) = self.start_remote_photo(request_id, arguments, tool_use_id, cx) {
                self.answer_tool(request_id, ToolOutput::error(error), cx);
            }
            return;
        }
        if crate::tools::is_subagent_tool(tool) && !matches!(self.origin, SessionOrigin::User) {
            self.answer_tool(
                request_id,
                ToolOutput::error("Only parent sessions can manage agents."),
                cx,
            );
            return;
        }
        if runs_in_window(tool) {
            if self.is_flow() {
                let refusal = ApprovalRefusal::Unattended.for_agent();
                self.answer_tool(request_id, ToolOutput::error(refusal), cx);
                return;
            }
            self.note_step(request_id, tool_use_id);
        }
        if self.plugin_tools.tool(tool).is_some() {
            if self.is_flow() {
                match self.plugin_tools.check_flow_call(tool, arguments) {
                    Ok(is_foreign) => {
                        if is_foreign {
                            self.turn_read_foreign_text = true;
                        }
                    }
                    Err(error) => {
                        self.answer_tool(request_id, ToolOutput::error(error), cx);
                        return;
                    }
                }
            }
            let resolved_id = tool_use_id.map(str::to_owned).or_else(|| {
                // ACP's stdio MCP bridge does not receive ACP's `toolCallId`: match the
                // latest running/waiting tool entry for this Flux MCP tool so plugin step
                // summaries, excerpts, and confirmation cards attach to the right step.
                self.model.entries.iter().rev().find_map(|entry| {
                    if let EntryKind::Tool(t) = &entry.kind
                        && matches!(t.state, ToolState::Running | ToolState::Waiting)
                        && flux_agent::mcp::flux_tool(&t.name) == Some(tool)
                    {
                        Some(t.tool_use_id.clone())
                    } else {
                        None
                    }
                })
            });
            self.expect_text_of_call(request_id, tool);
            let session = cx.weak_entity();
            let started = self.plugin_tools.start_call(
                request_id,
                tool,
                arguments.clone(),
                resolved_id,
                session,
                cx,
            );
            if let Err(error) = started {
                self.taint.expected.remove(request_id);
                self.answer_tool(request_id, ToolOutput::error(error), cx);
            }
        } else {
            if let SessionOrigin::Flow(policy) = &self.origin
                && (tool == "open_file" || !policy.allow_workspace_tools || policy.tainted)
            {
                self.answer_tool(
                    request_id,
                    ToolOutput::error("Workspace tools are disabled in this automation run."),
                    cx,
                );
                return;
            }
            self.expect_text_of_call(request_id, tool);
            cx.emit(SessionEvent::ToolCall {
                request: request_id.to_owned(),
                tool: tool.to_owned(),
                input: arguments.clone(),
            });
        }
    }

    pub(in crate::model::session) fn cancel_mcp_call(
        &mut self,
        request_id: &str,
        cx: &mut Context<Self>,
    ) {
        if self.has_remote_photo(request_id) {
            self.cancel_remote_photo(CallEnd::Withdrawn, cx);
            return;
        }
        self.taint.expected.remove(request_id);
        self.withdraw_approvals(Some(request_id), cx);
        self.plugin_tools.withdraw(request_id, cx);
    }

    pub(in crate::model::session) fn end_plugin_calls(
        &mut self,
        plugin: Option<&str>,
        end: CallEnd,
        cx: &mut Context<Self>,
    ) {
        if plugin.is_none_or(|name| name == "flux.remote") {
            self.cancel_remote_photo(end, cx);
        }
        if plugin.is_none() {
            self.withdraw_approvals(None, cx);
        }
        let ended = self.plugin_tools.end_calls(plugin, end, cx);
        let mut changes = Vec::new();
        for (request, card) in ended {
            self.taint.expected.remove(&request);
            if card {
                changes.extend(self.model.resolve(
                    &request,
                    &Answer::Deny {
                        message: String::new(),
                        interrupt: false,
                    },
                ));
            }
            let error = match end {
                CallEnd::Interrupted => Some("The user interrupted the call.".to_string()),
                CallEnd::PluginStopped => Some(format!(
                    "The plugin {} stopped before it answered.",
                    plugin.unwrap_or("of this tool")
                )),
                CallEnd::Withdrawn => None,
            };
            if let Some(error) = error {
                self.answer_tool(&request, ToolOutput::error(error), cx);
            }
        }
        if !changes.is_empty() {
            self.emit(changes, cx);
        }
    }

    pub(crate) fn end_plugin_calls_on_close(&mut self, cx: &mut Context<Self>) {
        self.end_plugin_calls(None, CallEnd::Withdrawn, cx);
    }

    pub(in crate::model::session) fn handle_edit_hook(
        &mut self,
        request_id: &str,
        path: &Path,
        cx: &mut Context<Self>,
    ) {
        cx.emit(SessionEvent::FilesChanged(vec![path.to_path_buf()]));
        cx.emit(SessionEvent::EditHook {
            request: request_id.to_owned(),
            path: path.to_path_buf(),
        });
        let request = request_id.to_owned();
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(EDIT_HOOK_WAIT).await;
            this.update(cx, |this, cx| this.answer_edit_hook(&request, None, cx))
                .ok();
        })
        .detach();
    }
}
