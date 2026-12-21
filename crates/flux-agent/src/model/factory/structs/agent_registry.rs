use std::sync::Arc;

use crate::model::factory::AgentFactory;

/// Ordered registry of all agent factories available in Flux.
#[derive(Default, Clone)]
pub struct AgentRegistry {
    pub(in crate::model::factory) factories: Vec<Arc<dyn AgentFactory>>,
}
