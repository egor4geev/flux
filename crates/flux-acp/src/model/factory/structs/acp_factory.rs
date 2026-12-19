#[cfg(doc)]
use flux_agent::factory::AgentFactory;

use crate::model::factory::AcpProfile;

/// [`AgentFactory`] implementation backed by any ACP v1 CLI agent.
pub struct AcpFactory {
    pub(in crate::model::factory) profile: AcpProfile,
}
