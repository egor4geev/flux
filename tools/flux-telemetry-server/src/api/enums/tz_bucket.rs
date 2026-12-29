use serde::{Deserialize, Serialize};
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TzBucket {
    #[serde(rename = "UTC+3")]
    VUtcplus3,
    #[serde(rename = "UTC+0..+2")]
    VUtcplus0Plus2,
    #[serde(rename = "UTC+4..+7")]
    VUtcplus4Plus7,
    #[serde(rename = "UTC+8..+12")]
    VUtcplus8Plus12,
    #[serde(rename = "UTC-8..-4")]
    VUtcTo8To4,
    #[serde(rename = "other")]
    VOther,
}
