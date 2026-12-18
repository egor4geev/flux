use std::thread;

use flux_agent::factory::{AgentConnection, AgentError};
use flux_agent::mcp::{McpServer, ToolOutput};
use flux_agent::session::Answer;
use flux_agent::types::{AgentId, Priority, UserInput};
use futures::executor::block_on;
use serde_json::json;

use crate::model::factory::{ClaudeConnection, lock, send_fire_and_forget};
use crate::protocol::HostRequest;
use crate::translate::ClaudeTranslator;
use crate::types::{Effort, PermissionMode};

impl AgentConnection for ClaudeConnection {
    fn agent_id(&self) -> &AgentId {
        &self.agent_id
    }

    fn pid(&self) -> Option<u32> {
        Some(self.process.pid())
    }

    fn send(&self, input: UserInput) -> Result<Option<String>, AgentError> {
        let uuid = self.process.send_user(&input);
        lock(&self.state)
            .translator
            .note_user_sent(&uuid, input.priority == Some(Priority::Now));
        Ok(Some(uuid))
    }

    fn send_shell_context(
        &self,
        command: &str,
        stdout: &str,
        stderr: &str,
        exit_code: Option<i32>,
        answer: bool,
    ) -> Result<(), AgentError> {
        self.process
            .send_context(&crate::shell::input_record(command), false);
        self.process.send_context(
            &crate::shell::output_record(stdout, stderr, exit_code),
            answer,
        );
        lock(&self.state)
            .translator
            .record_quiet(if answer { 1 } else { 2 });
        Ok(())
    }

    fn interrupt(&self) -> Result<(), AgentError> {
        send_fire_and_forget(&self.process, HostRequest::Interrupt);
        Ok(())
    }

    fn cancel_queued(&self, uuid: &str) -> Result<(), AgentError> {
        send_fire_and_forget(&self.process, HostRequest::CancelQueued(uuid.to_string()));
        Ok(())
    }

    fn answer(&self, request_id: &str, answer: Answer) -> Result<(), AgentError> {
        let payload = lock(&self.state)
            .translator
            .answer_pending(request_id, &answer);
        if let Some(payload) = payload {
            self.process.respond(request_id, payload);
        }
        Ok(())
    }

    fn answer_tool(&self, request_id: &str, output: ToolOutput) -> Result<(), AgentError> {
        let id = lock(&self.state).tool_calls.remove(request_id);
        if let Some(id) = id {
            self.process.respond(
                request_id,
                json!({ "mcp_response": McpServer::result(&id, &output) }),
            );
        }
        Ok(())
    }

    fn answer_edit_hook(
        &self,
        request_id: &str,
        diagnostics: Option<String>,
    ) -> Result<(), AgentError> {
        let Some(mut response) = lock(&self.state).edit_hooks.remove(request_id) else {
            return Ok(());
        };
        if let Some(problems) = diagnostics.filter(|problems| !problems.trim().is_empty()) {
            let context = match response["hookSpecificOutput"]["additionalContext"].as_str() {
                Some(note) => format!("{note}\n\n{problems}"),
                None => problems,
            };
            response["hookSpecificOutput"] = json!({
                "hookEventName": "PostToolUse",
                "additionalContext": context,
            });
        }
        self.process.respond(request_id, response);
        Ok(())
    }

    fn set_mode(&self, mode_id: &str) -> Result<(), AgentError> {
        let mode = PermissionMode::from_wire(mode_id)
            .ok_or_else(|| AgentError::Other(format!("Unknown Claude mode: {mode_id}")))?;
        send_fire_and_forget(&self.process, HostRequest::SetPermissionMode(mode));
        Ok(())
    }

    fn set_model(&self, model_id: Option<&str>) -> Result<(), AgentError> {
        send_fire_and_forget(
            &self.process,
            HostRequest::SetModel(model_id.map(str::to_string)),
        );
        Ok(())
    }

    fn set_effort(&self, effort_id: Option<&str>) -> Result<(), AgentError> {
        let effort = effort_id.and_then(Effort::from_wire);
        send_fire_and_forget(&self.process, HostRequest::SetEffort(effort));
        Ok(())
    }

    fn rename(&self, title: &str) -> Result<(), AgentError> {
        send_fire_and_forget(&self.process, HostRequest::RenameSession(title.to_string()));
        Ok(())
    }

    fn stop_task(&self, task_id: &str) -> Result<(), AgentError> {
        send_fire_and_forget(&self.process, HostRequest::StopTask(task_id.to_string()));
        Ok(())
    }

    fn refresh_context(&self) -> Result<(), AgentError> {
        let rx = self.process.request(&HostRequest::GetContextUsage);
        let events = self.events.clone();
        let _ = thread::Builder::new()
            .name("claude-context".into())
            .spawn(move || {
                if let Ok(Ok(response)) = block_on(rx)
                    && let Some(event) = ClaudeTranslator::translate_context(&response)
                {
                    let _ = events.unbounded_send(event);
                }
            });
        Ok(())
    }

    fn fetch_limits(&self) -> Result<(), AgentError> {
        let rx = self.process.request(&HostRequest::GetUsage);
        let events = self.events.clone();
        let _ = thread::Builder::new()
            .name("claude-usage".into())
            .spawn(move || {
                if let Ok(Ok(response)) = block_on(rx)
                    && let Some(event) = ClaudeTranslator::translate_usage(&response)
                {
                    let _ = events.unbounded_send(event);
                }
            });
        Ok(())
    }

    fn close(&self) {
        self.process.close();
    }

    fn kill(&self) {
        self.process.kill();
    }
}
