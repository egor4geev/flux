use crate::agents::model::store::{AgentRuntimeState, CliState};

impl Default for AgentRuntimeState {
    fn default() -> Self {
        Self {
            cli: CliState::Checking,
            tier: None,
            models: Vec::new(),
            modes: Vec::new(),
            efforts: Vec::new(),
            commands: Vec::new(),
            default_model: None,
        }
    }
}
