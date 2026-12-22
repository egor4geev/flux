use std::thread;
use std::time::Duration;

use flux_agent::factory::{AgentConnection, AgentError, AgentEvent};
use flux_agent::mcp::ToolOutput;
use flux_agent::session::Answer;
use flux_agent::types::{AgentId, MessageLifecycle, ModeRole, UserInput};

use crate::model::factory::{
    CodexConnection, QueuedCommand, apply_mode_to_translator, dispatch_rename, dispatch_send,
    prompt_title, spawn_limits_fetch,
};
use crate::process::lock;
use crate::protocol::{mode_role_from_id, thread_unsubscribe_params, turn_interrupt_params};

impl AgentConnection for CodexConnection {
    fn agent_id(&self) -> &AgentId {
        &self.agent_id
    }

    fn pid(&self) -> Option<u32> {
        Some(self.process.pid())
    }

    fn send(&self, input: UserInput) -> Result<Option<String>, AgentError> {
        let (thread_id, uuid) = {
            let mut guard = lock(&self.state);
            if guard.init_failed {
                return Err(AgentError::Protocol(
                    "Codex session failed to initialize".into(),
                ));
            }
            let uuid = format!("codex-msg-{}", guard.next_msg_id);
            guard.next_msg_id += 1;
            guard.translator.note_user_prompt(&input.text);
            if !guard.titled
                && let Some(title) = prompt_title(&input.text)
            {
                // Codex doesn't name a chat itself: until it's renamed, its first prompt is its
                // name, as Codex's own list shows an unnamed thread (tabs, the console, Flux Remote).
                guard.titled = true;
                let _ = self
                    .events_tx
                    .unbounded_send(AgentEvent::TitleUpdated(title));
            }
            match guard.thread_id.clone() {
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
        dispatch_send(
            &self.process,
            &self.state,
            &self.events_tx,
            thread_id,
            uuid.clone(),
            input,
        )?;
        Ok(Some(uuid))
    }

    fn interrupt(&self) -> Result<(), AgentError> {
        let (thread_id, active_turn_id) = {
            let mut guard = lock(&self.state);
            let mut remaining = Vec::with_capacity(guard.queued.len());
            for cmd in guard.queued.drain(..) {
                match cmd {
                    QueuedCommand::Send { uuid, .. } => {
                        let _ = self.events_tx.unbounded_send(AgentEvent::UserLifecycle {
                            uuid,
                            state: MessageLifecycle::Cancelled,
                        });
                    }
                    other => remaining.push(other),
                }
            }
            guard.queued = remaining;
            for ev in guard.translator.clear_pending(true) {
                let _ = self.events_tx.unbounded_send(ev);
            }
            (
                guard.thread_id.clone(),
                guard.translator.active_turn_id().map(str::to_string),
            )
        };
        if let (Some(thread_id), Some(turn_id)) = (thread_id, active_turn_id) {
            let process = self.process.clone();
            let _ = thread::Builder::new()
                .name("codex-interrupt".into())
                .spawn(move || {
                    let _ = process.request_sync(
                        "turn/interrupt",
                        turn_interrupt_params(&thread_id, &turn_id),
                        Duration::from_secs(5),
                    );
                });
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
        let mode = {
            let mut guard = lock(&self.state);
            let strip = guard.policy.strip_user_extra_args;
            let effective_mode =
                if strip && mode_role_from_id(mode_id) == ModeRole::BypassPermissions {
                    "default".to_string()
                } else {
                    mode_id.to_string()
                };
            guard.active_mode = effective_mode.clone();
            apply_mode_to_translator(&mut guard.translator, &effective_mode, strip);
            effective_mode
        };
        let _ = self.events_tx.unbounded_send(AgentEvent::ConfigUpdated {
            models: None,
            modes: None,
            efforts: None,
            current_model: None,
            current_mode: Some(mode),
            current_effort: None,
        });
        Ok(())
    }

    fn set_model(&self, model_id: Option<&str>) -> Result<(), AgentError> {
        let updated = model_id.filter(|s| !s.is_empty()).map(str::to_string);
        lock(&self.state).active_model = updated.clone();
        if let Some(model) = updated {
            let _ = self.events_tx.unbounded_send(AgentEvent::ConfigUpdated {
                models: None,
                modes: None,
                efforts: None,
                current_model: Some(model),
                current_mode: None,
                current_effort: None,
            });
        }
        Ok(())
    }

    fn set_effort(&self, effort_id: Option<&str>) -> Result<(), AgentError> {
        let updated = effort_id.filter(|s| !s.is_empty()).map(str::to_string);
        lock(&self.state).active_effort = updated.clone();
        if let Some(effort) = updated {
            let _ = self.events_tx.unbounded_send(AgentEvent::ConfigUpdated {
                models: None,
                modes: None,
                efforts: None,
                current_model: None,
                current_mode: None,
                current_effort: Some(effort),
            });
        }
        Ok(())
    }

    fn rename(&self, title: &str) -> Result<(), AgentError> {
        let title = title.trim().to_string();
        if title.is_empty() {
            return Ok(());
        }
        let thread_id = {
            let mut guard = lock(&self.state);
            guard.titled = true;
            match guard.thread_id.clone() {
                Some(id) => id,
                None => {
                    guard.queued.push(QueuedCommand::Rename(title));
                    return Ok(());
                }
            }
        };
        dispatch_rename(&self.process, &self.events_tx, thread_id, title);
        Ok(())
    }

    fn fetch_limits(&self) -> Result<(), AgentError> {
        spawn_limits_fetch(
            self.process.clone(),
            self.state.clone(),
            self.events_tx.clone(),
            true,
        );
        Ok(())
    }

    fn close(&self) {
        if let Some(thread_id) = lock(&self.state).thread_id.clone() {
            let _ = self.process.request_sync(
                "thread/unsubscribe",
                thread_unsubscribe_params(&thread_id),
                Duration::from_millis(1500),
            );
        }
        if let Some(bridge) = &self.bridge {
            bridge.stop();
        }
        self.process.close();
        if let Some(private) = &self.private {
            private.remove();
        }
    }

    fn kill(&self) {
        if let Some(bridge) = &self.bridge {
            bridge.stop();
        }
        self.process.kill();
        if let Some(private) = &self.private {
            private.remove();
        }
    }
}
