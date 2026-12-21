use std::sync::Arc;

use flux_agent::factory::AgentFactory;

use crate::services::builder_fake::FakeBuilderFactory;

/// The fake in place of `inner` (whose name, icon and settings it keeps).
pub(crate) fn wrap(inner: Arc<dyn AgentFactory>) -> Arc<dyn AgentFactory> {
    Arc::new(FakeBuilderFactory { inner })
}
