#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum DisplayScale {
    #[serde(rename = "1x")]
    X1,
    #[serde(rename = "1.25-1.5x")]
    X125To15,
    #[serde(rename = "2x")]
    X2,
    #[serde(rename = ">2x")]
    Gt2,
}
