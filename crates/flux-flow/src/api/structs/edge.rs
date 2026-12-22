use serde::{Deserialize, Serialize};

use crate::api::implementations::defaults::default_input_port;
use crate::model::{EdgeId, NodeId};

/// Directed wire between an output port of `from` and an input port of `to`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Edge {
    pub id: EdgeId,
    pub from: NodeId,
    pub from_port: String,
    pub to: NodeId,
    #[serde(default = "default_input_port")]
    pub to_port: String,
    #[serde(default)]
    pub label: Option<String>,
}
