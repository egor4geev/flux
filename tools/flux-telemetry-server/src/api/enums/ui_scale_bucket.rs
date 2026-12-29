use serde::{Deserialize, Serialize};
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum UiScaleBucket {
    #[serde(rename = "<100%")]
    VLess100,
    #[serde(rename = "100%")]
    V100,
    #[serde(rename = "110-125%")]
    V110To125,
    #[serde(rename = ">=150%")]
    VAtleast150,
}
