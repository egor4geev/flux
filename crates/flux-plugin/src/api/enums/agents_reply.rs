//! Replies to [`AgentsCall`].

use crate::api::AgentInfo;

/// Replies to [`AgentsCall`].
///
/// [`AgentsCall`]: crate::api::AgentsCall
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AgentsReply {
    Default(Option<AgentInfo>),
    List(Vec<AgentInfo>),
    Done,
}
