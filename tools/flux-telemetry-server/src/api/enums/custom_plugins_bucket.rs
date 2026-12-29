use serde::{Deserialize, Serialize};
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum CustomPluginsBucket {
    #[serde(rename = "0")]
    V0,
    #[serde(rename = "1-2")]
    V1To2,
    #[serde(rename = "3+")]
    V3plus,
}
