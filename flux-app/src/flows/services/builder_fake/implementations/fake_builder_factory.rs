use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use flux_agent::config::{AgentSettings, SettingField};
use flux_agent::factory::{AgentConnection, AgentError, AgentEvent, AgentFactory, AgentStatus};
use flux_agent::region::RouteKey;
use flux_agent::types::{AgentDescriptor, Capabilities, EffortOption, ModeOption, ModelOption};
use flux_agent::{SessionStartOptions, TerminalCommand};
use futures::channel::mpsc::{UnboundedReceiver, unbounded};

use crate::flows::services::builder_fake::{FakeBuilderFactory, FakeConnection};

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
