#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum TzBucket {
    #[serde(rename = "UTC+3")]
    UtcPlus3,
    #[serde(rename = "UTC+0..+2")]
    Utc0To2,
    #[serde(rename = "UTC+4..+7")]
    Utc4To7,
    #[serde(rename = "UTC+8..+12")]
    Utc8To12,
    #[serde(rename = "UTC-8..-4")]
    UtcMinus8To4,
    #[serde(rename = "other")]
    Other,
}
