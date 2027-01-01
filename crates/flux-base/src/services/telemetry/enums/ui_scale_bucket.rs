#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum UiScaleBucket {
    #[serde(rename = "<100%")]
    Lt100,
    #[serde(rename = "100%")]
    Pct100,
    #[serde(rename = "110-125%")]
    Pct110To125,
    #[serde(rename = ">=150%")]
    Ge150,
}
