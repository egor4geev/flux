use flux_agent::{EffortOption, ModelOption};

/// What an agent offers a block: its models (the account default alias left out — «As in
/// settings» stands for it) and efforts, as its last check listed them (`agent-probe-cache.json`);
/// the factory's own efforts when the check listed none.
#[derive(Clone, Default)]
pub(in crate::flows::ui) struct AgentChoices {
    pub(in crate::flows::ui::inspector) models: Vec<ModelOption>,
    pub(in crate::flows::ui::inspector) efforts: Vec<EffortOption>,
}
