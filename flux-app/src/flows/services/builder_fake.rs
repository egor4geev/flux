//! A deterministic builder agent for headless scenarios (`FLUX_FLOW_FAKE_AGENT=1`): the real
//! agent's descriptor and settings, a made-up conversation. Its first reply asks one clarifying
//! question; then it thinks, writes a short text and a valid ```flux-flow block, streamed in
//! small steps so the chat can be photographed mid-way. A message with «сломан» or "broken"
//! gets an invalid workflow (a cycle) — Flux's automatic report then gets a valid one.
//! `FLUX_FLOW_FAKE_STEP_MS` — the pause between streamed pieces (default 120 ms).

use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use flux_agent::config::{AgentSettings, SettingField};
use flux_agent::factory::{AgentConnection, AgentError, AgentEvent, AgentFactory, AgentStatus};
use flux_agent::region::RouteKey;
use flux_agent::session::{Answer, TurnSummary};
use flux_agent::types::{
    AgentDescriptor, AgentId, Capabilities, EffortOption, ModeOption, ModelOption, UserInput,
};
use flux_agent::{SessionStartOptions, TerminalCommand};
use futures::channel::mpsc::{UnboundedReceiver, UnboundedSender, unbounded};

use crate::flows::view::ai_builder::{AiBuilderMode, fake_ai_build_flow};

/// The fake in place of `inner` (whose name, icon and settings it keeps).
pub(in crate::flows) fn wrap(inner: Arc<dyn AgentFactory>) -> Arc<dyn AgentFactory> {
    Arc::new(FakeBuilderFactory { inner })
}

struct FakeBuilderFactory {
    inner: Arc<dyn AgentFactory>,
}

impl AgentFactory for FakeBuilderFactory {
    fn descriptor(&self) -> &AgentDescriptor {
        self.inner.descriptor()
    }

    fn capabilities(&self) -> &Capabilities {
        self.inner.capabilities()
    }

    fn settings_schema(&self) -> &[SettingField] {
        self.inner.settings_schema()
    }

    fn default_modes(&self) -> Vec<ModeOption> {
        self.inner.default_modes()
    }

    fn default_efforts(&self) -> Vec<EffortOption> {
        self.inner.default_efforts()
    }

    fn new_session_id(&self) -> Option<String> {
        Some(format!(
            "fake-builder-{}",
            NEXT_ID.fetch_add(1, Ordering::Relaxed)
        ))
    }

    fn probe(&self, settings: &AgentSettings) -> AgentStatus {
        self.inner.probe(settings)
    }

    fn effective_route(&self, settings: &AgentSettings) -> RouteKey {
        self.inner.effective_route(settings)
    }

    fn login_command(&self, settings: &AgentSettings) -> Option<TerminalCommand> {
        self.inner.login_command(settings)
    }

    fn start_session(
        &self,
        options: SessionStartOptions,
    ) -> Result<(Box<dyn AgentConnection>, UnboundedReceiver<AgentEvent>), AgentError> {
        let (tx, rx) = unbounded();
        let efforts = self.inner.default_efforts();
        let model = |id: &str, name: &str| ModelOption {
            id: id.into(),
            display_name: name.into(),
            description: String::new(),
            resolved: None,
            efforts: efforts.clone(),
            disabled: false,
            supports_auto_mode: true,
        };
        let _ = tx.unbounded_send(AgentEvent::Ready {
            session_id: options.session_id.clone(),
            version: None,
            account: None,
            tier: None,
            models: vec![model("opus", "Opus"), model("sonnet", "Sonnet")],
            modes: self.inner.default_modes(),
            efforts: efforts.clone(),
            current_model: options.model.clone().or(Some("opus".into())),
            current_mode: options.mode.clone(),
            current_effort: options.effort.clone(),
            commands: Vec::new(),
        });
        Ok((
            Box::new(FakeConnection {
                agent_id: self.inner.descriptor().id.clone(),
                tx: Arc::new(Mutex::new(Some(tx))),
                turns: Arc::new(AtomicU32::new(0)),
                stop: Arc::new(AtomicBool::new(false)),
            }),
            rx,
        ))
    }

    fn delete_session(
        &self,
        _settings: &AgentSettings,
        _cwd: &Path,
        _session_id: &str,
    ) -> Result<(), AgentError> {
        Ok(())
    }
}

static NEXT_ID: AtomicU32 = AtomicU32::new(1);

struct FakeConnection {
    agent_id: AgentId,
    tx: Arc<Mutex<Option<UnboundedSender<AgentEvent>>>>,
    turns: Arc<AtomicU32>,
    stop: Arc<AtomicBool>,
}

fn step() -> Duration {
    let ms = std::env::var("FLUX_FLOW_FAKE_STEP_MS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(120);
    Duration::from_millis(ms)
}

/// The reply to the `turn`th message `text`: thoughts and the answer.
fn script(turn: u32, text: &str) -> (&'static str, String) {
    if turn == 0 {
        return (
            "Разбираю запрос: нужен запуск по расписанию и отчёт.",
            "Уточню пару моментов:\n\n\
             1. Как часто запускать — каждый час или по будням в 9:00?\n\
             2. Куда присылать отчёт — только во Flux или ещё и в Flux Remote?"
                .to_string(),
        );
    }
    let lower = text.to_lowercase();
    if lower.contains("сломан") || lower.contains("broken") {
        let cyclic = r#"{
  "name": "Сломанный сценарий",
  "nodes": [
    { "id": "a", "title": "A", "kind": { "type": "flux_op", "op": "notify", "title_template": "x", "body_template": "y", "also_remote": false } },
    { "id": "b", "title": "B", "kind": { "type": "flux_op", "op": "notify", "title_template": "x", "body_template": "y", "also_remote": false } }
  ],
  "edges": [
    { "id": "e1", "from": "a", "from_port": "ok", "to": "b", "to_port": "in" },
    { "id": "e2", "from": "b", "from_port": "ok", "to": "a", "to_port": "in" }
  ]
}"#;
        return (
            "Собираю черновой вариант.",
            format!("Вот черновой вариант.\n\n```flux-flow\n{cyclic}\n```"),
        );
    }
    let flow = fake_ai_build_flow(
        "Проверка проекта по расписанию",
        AiBuilderMode::CreateNew,
        None,
        &[],
        None,
    );
    // The groups go as a real agent writes them: by their blocks, without frames.
    let mut value = serde_json::to_value(&flow).unwrap_or_default();
    value["zones"] = serde_json::json!([
        { "id": "z-prepare", "title": "Подготовка", "tone": "input", "nodes": ["schedule", "worktree"] },
        { "id": "z-work", "title": "Работа агента", "tone": "autonomous", "nodes": ["agent", "check", "notify"] }
    ]);
    let json = serde_json::to_string_pretty(&value).unwrap_or_else(|_| "{}".into());
    (
        "Выбираю блоки: таймер, рабочая копия, агент, проверка, уведомление.",
        format!(
            "Готово: каждый час создаю рабочую копию, агент разбирает задачи, \
             затем проверка проекта и уведомление, если она не прошла.\n\n\
             ```flux-flow\n{json}\n```"
        ),
    )
}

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
