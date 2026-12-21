use serde::{Deserialize, Serialize};

/// Stable identifier of a node within a [`Flow`].
///
/// [`Flow`]: crate::Flow
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct NodeId(pub String);
