use std::sync::atomic::{AtomicBool, AtomicU32};
use std::sync::{Arc, Mutex};

use flux_agent::factory::AgentEvent;
use flux_agent::types::AgentId;
use futures::channel::mpsc::UnboundedSender;

pub(in crate::flows::services::builder_fake) struct FakeConnection {
    pub(in crate::flows::services::builder_fake) agent_id: AgentId,
    pub(in crate::flows::services::builder_fake) tx:
        Arc<Mutex<Option<UnboundedSender<AgentEvent>>>>,
    pub(in crate::flows::services::builder_fake) turns: Arc<AtomicU32>,
    pub(in crate::flows::services::builder_fake) stop: Arc<AtomicBool>,
}
