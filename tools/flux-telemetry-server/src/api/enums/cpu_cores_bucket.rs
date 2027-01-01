use serde::{Deserialize, Serialize};
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum CpuCoresBucket {
    #[serde(rename = "<=4")]
    VBelow4,
    #[serde(rename = "6-8")]
    V6To8,
    #[serde(rename = "10-12")]
    V10To12,
    #[serde(rename = ">=14")]
    VAtleast14,
}
