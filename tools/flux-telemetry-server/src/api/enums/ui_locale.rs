use serde::{Deserialize, Serialize};
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum UiLocale {
    #[serde(rename = "ru")]
    VRu,
    #[serde(rename = "en")]
    VEn,
    #[serde(rename = "other")]
    VOther,
}
