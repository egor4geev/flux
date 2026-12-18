use serde::{Deserialize, Serialize};

use crate::api::{LayoutPoint, NodeKind};
use crate::model::graph::NodeId;

/// A single block on the workflow canvas.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Node {
    pub id: NodeId,
    pub title: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub position: LayoutPoint,
    pub kind: NodeKind,
}
