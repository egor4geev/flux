//! One quota group when an agent tracks separate pools for different model families (API 0.7).

/// One quota group when an agent tracks separate pools for different model families (API 0.7).
#[derive(Debug, Clone, PartialEq)]
pub struct UsageGroup {
    pub name: String,
    pub five_hour: Option<(u8, i64)>,
    pub seven_day: Option<(u8, i64)>,
}
