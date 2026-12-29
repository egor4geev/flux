use serde::{Deserialize, Serialize};
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum DisplayScale {
    #[serde(rename = "1x")]
    V1x,
    #[serde(rename = "1.25-1.5x")]
    V125To15x,
    #[serde(rename = "2x")]
    V2x,
    #[serde(rename = ">2x")]
    VOver2x,
}
