#[derive(Debug, Default, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StatsQuery {
    pub days: Option<u32>,
    pub weeks: Option<u32>,
    pub limit: Option<u32>,
    pub channel: Option<String>,
    pub exclude_internal: Option<String>,
}
