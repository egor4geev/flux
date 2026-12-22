use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Instant;

#[cfg(doc)]
use flux_agent::factory::AgentFactory;

use crate::model::factory::AcpProfile;

type AuthCache = Option<(PathBuf, flux_agent::ProxyConfig, Instant)>;

/// [`AgentFactory`] implementation backed by any ACP v1 CLI agent.
pub struct AcpFactory {
    pub(in crate::model::factory) profile: AcpProfile,
    /// Recent successful auth check `(cli_path, proxy, checked_at)` so `fetch_limits` skips
    /// spawning a redundant `agy acp` `initialize` + `session/list` round-trip.
    pub(in crate::model::factory) auth_cache: Arc<Mutex<AuthCache>>,
}
