use crate::agents::model::store::{AgentRuntimeState, CachedAgent, CliState};

impl CachedAgent {
    pub(in crate::agents::model::store) fn to_runtime_state(&self) -> AgentRuntimeState {
        AgentRuntimeState {
            cli: CliState::Ready {
                executable: self.executable.clone(),
                version: self.version.clone(),
                account: self.account.clone(),
            },
            tier: self.tier.clone(),
            models: self.models.clone(),
            modes: self.modes.clone(),
            efforts: self.efforts.clone(),
            commands: self.commands.clone(),
            default_model: self.default_model.clone(),
        }
    }
}
