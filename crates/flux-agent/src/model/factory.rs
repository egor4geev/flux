//! The multi-agent factory contract: [`AgentFactory`], [`AgentConnection`], [`AgentRegistry`],
//! and [`AgentEvent`].
//!
//! Adding a new agent to Flux means implementing [`AgentFactory`] and [`AgentConnection`] and
//! registering the factory in [`AgentRegistry`]. Windows, settings, commit panel, and the remote
//! plugin hub stay unchanged.

/// The structs, one per file.
mod structs {
    pub(super) mod agent_registry;
}
/// The methods of the type above: one file, named as the type's file.
mod implementations {
    mod agent_registry;
}

pub use crate::api::{
    AgentConnection, AgentError, AgentEvent, AgentFactory, AgentStatus, AuthMethod,
    SessionStartOptions, TerminalCommand,
};
pub use structs::agent_registry::AgentRegistry;
