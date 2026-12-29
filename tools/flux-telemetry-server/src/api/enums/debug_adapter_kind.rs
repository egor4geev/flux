use serde::{Deserialize, Serialize};
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum DebugAdapterKind {
    #[serde(rename = "node")]
    Node,
    #[serde(rename = "python")]
    Python,
    #[serde(rename = "codelldb")]
    Codelldb,
    #[serde(rename = "delve")]
    Delve,
    #[serde(rename = "custom")]
    Custom,
}
