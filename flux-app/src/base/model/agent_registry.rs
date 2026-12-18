//! App-wide registry of coding agent factories ([`flux_agent::AgentRegistry`]).
//!
//! This is the only module in `flux-app` that names concrete agent crates (`flux-claude`,
//! `flux-acp`, and `flux-codex`). Everything else in the application — windows, console, chat,
//! composer, cards, commit panel, region guard, settings, and the remote plugin hub — talks
//! exclusively to [`flux_agent::AgentFactory`], [`flux_agent::AgentConnection`],
//! [`flux_agent::Session`], and [`flux_agent::Capabilities`].

/// The structs, one per file.
mod structs {
    pub(super) mod global_agent_registry;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    pub(super) mod agent_lookup;
    pub(super) mod default_agent;
    pub(super) mod enabled_agents;
    pub(super) mod global_agent_registry;
}

pub use implementations::agent_lookup::agent_settings;
pub use implementations::agent_lookup::all_factories;
pub use implementations::agent_lookup::descriptor;
pub use implementations::agent_lookup::display_name;
pub use implementations::agent_lookup::factory;
pub use implementations::agent_lookup::init;
pub use implementations::agent_lookup::registry;
pub use implementations::default_agent::default_agent_name;
pub use implementations::default_agent::default_enabled_factory;
pub use implementations::default_agent::default_factory;
pub use implementations::enabled_agents::enabled_factories;
pub use implementations::enabled_agents::has_enabled_agent;

use structs::global_agent_registry::GlobalAgentRegistry;
