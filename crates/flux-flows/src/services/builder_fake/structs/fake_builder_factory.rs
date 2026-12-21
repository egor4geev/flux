use std::sync::Arc;

use flux_agent::factory::AgentFactory;

pub(in crate::services::builder_fake) struct FakeBuilderFactory {
    pub(in crate::services::builder_fake) inner: Arc<dyn AgentFactory>,
}
