#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct GitTotals {
    pub commit: u64,
    pub push: u64,
    pub merge: u64,
}
