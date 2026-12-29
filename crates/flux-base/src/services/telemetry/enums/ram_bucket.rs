#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum RamBucket {
    #[serde(rename = "<=8gb")]
    Le8Gb,
    #[serde(rename = "16gb")]
    Gb16,
    #[serde(rename = "24-32gb")]
    Gb24To32,
    #[serde(rename = "48-64gb")]
    Gb48To64,
    #[serde(rename = ">=96gb")]
    Ge96Gb,
}
