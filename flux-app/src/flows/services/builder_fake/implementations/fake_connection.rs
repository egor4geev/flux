use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::thread;

use flux_agent::factory::{AgentConnection, AgentError, AgentEvent};
use flux_agent::session::{Answer, TurnSummary};
use flux_agent::types::{AgentId, UserInput};

use crate::flows::services::builder_fake::{FakeConnection, script, step};

impl AgentConnection for FakeConnection {
    fn agent_id(&self) -> &AgentId {
        &self.agent_id
    }

    fn pid(&self) -> Option<u32> {
        None
    }

    fn send(&self, input: UserInput) -> Result<Option<String>, AgentError> {
        let turn = self.turns.fetch_add(1, Ordering::Relaxed);
        let tx = Arc::clone(&self.tx);
        let stop = Arc::clone(&self.stop);
        stop.store(false, Ordering::Relaxed);
        let (thought, answer) = script(turn, &input.text);
        thread::spawn(move || {
            let send = |event: AgentEvent| {
                tx.lock()
                    .ok()
                    .and_then(|tx| tx.as_ref().map(|tx| tx.unbounded_send(event).is_ok()))
                    .unwrap_or(false)
            };
            let pause = step();
            thread::sleep(pause);
            send(AgentEvent::MessageStart);
            send(AgentEvent::ThinkingStart);
            for word in thought.split_inclusive(' ') {
                if stop.load(Ordering::Relaxed) {
                    return;
                }
                send(AgentEvent::ThinkingDelta {
                    text: word.to_string(),
                    tokens: None,
                });
                thread::sleep(pause);
            }
            send(AgentEvent::ThinkingCommit {
                text: thought.to_string(),
                parent: None,
            });
            send(AgentEvent::TextStart);
            let chars: Vec<char> = answer.chars().collect();
            for piece in chars.chunks(48) {
                if stop.load(Ordering::Relaxed) {
                    send(AgentEvent::Interrupted);
                    send(AgentEvent::Idle);
                    return;
                }
                send(AgentEvent::TextDelta(piece.iter().collect()));
                thread::sleep(pause / 2);
            }
            send(AgentEvent::TextCommit {
                text: answer,
                parent: None,
            });
            send(AgentEvent::TurnFinished(TurnSummary {
                duration: pause * 10,
                cost_usd: 0.0,
                is_error: false,
                reason: None,
                errors: Vec::new(),
                new_lsp_errors: None,
            }));
            send(AgentEvent::Idle);
        });
        Ok(Some(format!("fake-user-{turn}")))
    }

    fn interrupt(&self) -> Result<(), AgentError> {
        self.stop.store(true, Ordering::Relaxed);
        Ok(())
    }

    fn answer(&self, _request_id: &str, _answer: Answer) -> Result<(), AgentError> {
        Ok(())
    }

    fn set_mode(&self, _mode_id: &str) -> Result<(), AgentError> {
        Ok(())
    }

    fn set_model(&self, _model_id: Option<&str>) -> Result<(), AgentError> {
        Ok(())
    }

    fn set_effort(&self, _effort_id: Option<&str>) -> Result<(), AgentError> {
        Ok(())
    }

    fn close(&self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Ok(mut tx) = self.tx.lock() {
            tx.take();
        }
    }
}
