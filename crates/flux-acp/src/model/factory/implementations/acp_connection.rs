use std::thread;
use std::time::Duration;

use flux_agent::factory::{AgentConnection, AgentError, AgentEvent};
use flux_agent::mcp::ToolOutput;
use flux_agent::session::Answer;
use flux_agent::types::{AgentId, MessageLifecycle, UserInput};

use crate::model::factory::{
    AcpConnection, QueuedCommand, dispatch_config_option, dispatch_prompt, spawn_limits_fetch,
};
use crate::process::lock;
use crate::protocol::{session_cancel_params, session_close_params};

// --- Live session connection ---

impl AgentConnection for AcpConnection {
    fn agent_id(&self) -> &AgentId {
        &self.agent_id
    }

    fn pid(&self) -> Option<u32> {
        Some(self.process.pid())
    }

    fn send(&self, input: UserInput) -> Result<Option<String>, AgentError> {
        let (session_id, uuid) = {
            let mut guard = lock(&self.state);
            if guard.init_failed {
                return Err(AgentError::Protocol(
                    "ACP session failed to initialize".into(),
                ));
            }
            let uuid = format!("acp-msg-{}", guard.next_msg_id);
            guard.next_msg_id += 1;
            match guard.session_id.clone() {
                Some(id) => (id, uuid),
                None => {
                    guard.queued.push(QueuedCommand::Send {
                        uuid: uuid.clone(),
                        input,
                    });
                    return Ok(Some(uuid));
                }
            }
        };
        dispatch_prompt(
            &self.process,
            &self.state,
            &self.events_tx,
            &self.cli_path,
            &self.proxy,
            self.antigravity_cli,
            &session_id,
            uuid.clone(),
            input,
        )?;
        Ok(Some(uuid))
    }

    fn interrupt(&self) -> Result<(), AgentError> {
        let running = {
            let mut guard = lock(&self.state);
            let mut cancelled = false;
            let mut remaining = Vec::with_capacity(guard.queued.len());
            for cmd in guard.queued.drain(..) {
                match cmd {
                    QueuedCommand::Send { uuid, .. } => {
                        cancelled = true;
                        let _ = self.events_tx.unbounded_send(AgentEvent::UserLifecycle {
                            uuid,
                            state: MessageLifecycle::Cancelled,
                        });
                    }
                    other => remaining.push(other),
                }
            }
            guard.queued = remaining;
            for ev in guard.translator.clear_pending_on_cancel() {
                let _ = self.events_tx.unbounded_send(ev);
            }
            let prompts = guard.translator.active_prompt_ids();
            if guard.session_id.is_none() {
                // The handshake is sending what waited for it: it cancels after the prompt is out.
                if guard.writing_prompt || !prompts.is_empty() {
                    guard.cancel_after_write = true;
                } else if cancelled {
                    let _ = self.events_tx.unbounded_send(AgentEvent::Interrupted);
                    let _ = self.events_tx.unbounded_send(AgentEvent::Idle);
                }
            }
            guard
                .session_id
                .clone()
                .filter(|_| !prompts.is_empty())
                .map(|id| (id, prompts))
        };
        if let Some((session_id, prompts)) = running {
            // Off the UI thread: an agent that hangs may not read its pipe. The prompts are checked
            // again there, so that a late cancel never reaches the next turn.
            let process = self.process.clone();
            let state = self.state.clone();
            thread::Builder::new()
                .name("acp-cancel".into())
                .spawn(move || {
                    let active = lock(&state).translator.active_prompt_ids();
                    if active.iter().any(|id| prompts.contains(id))
                        && process
                            .notify("session/cancel", session_cancel_params(&session_id))
                            .is_err()
                    {
                        eprintln!("flux: couldn't send session/cancel");
                    }
                })
                .map_err(AgentError::Io)?;
        }
        Ok(())
    }

    fn cancel_queued(&self, uuid: &str) -> Result<(), AgentError> {
        let mut guard = lock(&self.state);
        let before = guard.queued.len();
        guard.queued.retain(
            |cmd| !matches!(cmd, QueuedCommand::Send { uuid: queued_id, .. } if queued_id == uuid),
        );
        if guard.queued.len() < before {
            let _ = self.events_tx.unbounded_send(AgentEvent::UserLifecycle {
                uuid: uuid.to_string(),
                state: MessageLifecycle::Cancelled,
            });
        }
        Ok(())
    }

    fn answer(&self, request_id: &str, answer: Answer) -> Result<(), AgentError> {
        let encoded = lock(&self.state)
            .translator
            .encode_answer(request_id, &answer);
        if let Some((rpc_id, result)) = encoded {
            self.process.respond(&rpc_id, result)?;
        }
        Ok(())
    }

    fn answer_tool(&self, request_id: &str, output: ToolOutput) -> Result<(), AgentError> {
        match &self.bridge {
            Some(bridge) => bridge.answer_tool(request_id, output),
            None => Err(AgentError::Unsupported("mcp_tools")),
        }
    }

    fn set_mode(&self, mode_id: &str) -> Result<(), AgentError> {
        // A process that skips permissions can't be made to ask: the session stays in Bypass
        // rather than show a mode that asks while nothing is asked.
        let is_bypass = self.skips_permissions
            || crate::protocol::mode_role_from_id(mode_id)
                == flux_agent::ModeRole::BypassPermissions;
        let session_id = {
            let mut guard = lock(&self.state);
            guard.translator.set_bypass_permissions(is_bypass);
            if is_bypass {
                let _ = self.events_tx.unbounded_send(AgentEvent::ConfigUpdated {
                    models: None,
                    modes: None,
                    efforts: None,
                    current_model: None,
                    current_mode: Some(crate::protocol::BYPASS_PERMISSIONS_MODE_ID.into()),
                    current_effort: None,
                });
                return Ok(());
            }
            match guard.session_id.clone() {
                Some(id) => id,
                None => {
                    guard
                        .queued
                        .push(QueuedCommand::SetMode(mode_id.to_string()));
                    return Ok(());
                }
            }
        };
        dispatch_config_option(
            &self.process,
            &self.state,
            &self.events_tx,
            &session_id,
            "mode",
            mode_id,
        )
    }

    fn set_model(&self, model_id: Option<&str>) -> Result<(), AgentError> {
        let Some(model_id) = model_id else {
            return Ok(());
        };
        let session_id = {
            let mut guard = lock(&self.state);
            match guard.session_id.clone() {
                Some(id) => id,
                None => {
                    guard
                        .queued
                        .push(QueuedCommand::SetModel(model_id.to_string()));
                    return Ok(());
                }
            }
        };
        dispatch_config_option(
            &self.process,
            &self.state,
            &self.events_tx,
            &session_id,
            "model",
            model_id,
        )
    }

    fn set_effort(&self, effort_id: Option<&str>) -> Result<(), AgentError> {
        let Some(effort_id) = effort_id else {
            return Ok(());
        };
        let session_id = {
            let mut guard = lock(&self.state);
            match guard.session_id.clone() {
                Some(id) => id,
                None => {
                    guard
                        .queued
                        .push(QueuedCommand::SetEffort(effort_id.to_string()));
                    return Ok(());
                }
            }
        };
        dispatch_config_option(
            &self.process,
            &self.state,
            &self.events_tx,
            &session_id,
            "thought_level",
            effort_id,
        )
    }

    fn fetch_limits(&self) -> Result<(), AgentError> {
        if !self.antigravity_cli {
            return Err(AgentError::Unsupported("rate_limits"));
        }
        spawn_limits_fetch(
            self.cli_path.clone(),
            self.proxy.clone(),
            self.state.clone(),
            self.events_tx.clone(),
            true,
        );
        Ok(())
    }

    fn close(&self) {
        if let Some(session_id) = lock(&self.state).session_id.clone() {
            let _ = self.process.request_sync(
                "session/close",
                session_close_params(&session_id),
                Duration::from_secs(2),
            );
        }
        if let Some(bridge) = &self.bridge {
            bridge.stop();
        }
        self.process.close();
    }

    fn kill(&self) {
        if let Some(bridge) = &self.bridge {
            bridge.stop();
        }
        self.process.kill();
    }
}
