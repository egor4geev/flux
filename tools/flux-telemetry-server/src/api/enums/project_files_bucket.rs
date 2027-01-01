use serde::{Deserialize, Serialize};
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ProjectFilesBucket {
    #[serde(rename = "<100")]
    VLess100,
    #[serde(rename = "100-1k")]
    V100To1k,
    #[serde(rename = "1k-10k")]
    V1kTo10k,
    #[serde(rename = "10k-50k")]
    V10kTo50k,
    #[serde(rename = ">50k")]
    VOver50k,
}
