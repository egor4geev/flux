use crate::api::AgentDirectory;

/// Wraps an [`AgentDirectory`] for private/hidden-chat runs so routers skip agents that do not
/// support private sessions (ADR-046).
pub(in crate::model::engine) struct PrivateAgentDirectory<'a>(
    pub(in crate::model::engine) &'a dyn AgentDirectory,
);
