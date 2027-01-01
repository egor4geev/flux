use serde::{Deserialize, Serialize};
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum RamBucket {
    #[serde(rename = "<=8gb")]
    VBelow8gb,
    #[serde(rename = "16gb")]
    V16gb,
    #[serde(rename = "24-32gb")]
    V24To32gb,
    #[serde(rename = "48-64gb")]
    V48To64gb,
    #[serde(rename = ">=96gb")]
    VAtleast96gb,
}
