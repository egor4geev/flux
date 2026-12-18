//! `agent-remote` & `agents` (API 0.7; replaces 0.6's `claude-remote`): every coding agent session
//! of Flux for a plugin with the `agent-remote` (or `claude-remote`) permission, and read-only
//! `agents` metadata (available without special permission in window instances and services).

/// The code, by purpose: the WIT interfaces answered for the plugin's `State`, `HostState`'s
/// methods (named as its file), the functions.
mod implementations {
    pub(super) mod agents_host;
    pub(super) mod host_state;
    pub(super) mod remote_host;
    pub(super) mod wit_values;
}

pub(crate) use implementations::wit_values::broadcast_event;
pub(crate) use implementations::wit_values::event;

use implementations::wit_values::{
    agent_info, agent_region, answer, from_mode, limits, project, region, rollback_check, session,
    transcript_item,
};
