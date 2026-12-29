#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum CpuCoresBucket {
    #[serde(rename = "<=4")]
    Le4,
    #[serde(rename = "6-8")]
    C6To8,
    #[serde(rename = "10-12")]
    C10To12,
    #[serde(rename = ">=14")]
    Ge14,
}
