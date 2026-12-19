use serde::{Deserialize, Serialize};

/// Unique identifier of one workflow execution run.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct RunId(pub String);
