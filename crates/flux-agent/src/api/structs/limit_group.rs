use crate::LimitWindow;

/// One quota group when an agent tracks separate pools for different model families.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct LimitGroup {
    pub name: String,
    pub description: Option<String>,
    pub five_hour: Option<LimitWindow>,
    pub seven_day: Option<LimitWindow>,
}
