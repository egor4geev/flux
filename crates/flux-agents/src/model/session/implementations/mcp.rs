use crate::model::session::{AgentSession, SessionEvent, SessionOrigin};
use flux_agent::{EntryKind, ToolOutput, ToolState};
use gpui::Context;

impl AgentSession {
    pub(in crate::model::session) fn handle_mcp(
        &mut self,
        request_id: &str,
        tool: &str,
        arguments: &serde_json::Value,
        tool_use_id: Option<&str>,
        cx: &mut Context<Self>,
    ) {
        if crate::tools::is_subagent_tool(tool) && !matches!(self.origin, SessionOrigin::User) {
            self.answer_tool(
                request_id,
                ToolOutput::error("Only parent sessions can manage agents."),
                cx,
            );
            return;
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
            cx.emit(SessionEvent::ToolCall {
                request: request_id.to_owned(),
                tool: tool.to_owned(),
                input: arguments.clone(),
            });
        }
    }
}
