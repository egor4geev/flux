#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize,
)]
pub enum ProjectFilesBucket {
    #[default]
    #[serde(rename = "<100")]
    Lt100,
    #[serde(rename = "100-1k")]
    N100To1K,
    #[serde(rename = "1k-10k")]
    N1KTo10K,
    #[serde(rename = "10k-50k")]
    N10KTo50K,
    #[serde(rename = ">50k")]
    Gt50K,
}
