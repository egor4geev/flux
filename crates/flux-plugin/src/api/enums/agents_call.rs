//! Calls of the `agents` interface (API 0.7).

/// Calls of the `agents` interface (API 0.7): available in window instances and services alike,
/// with no special permission.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AgentsCall {
    Default,
    List,
    OpenSettings,
}
