/// Parsed standard 5-field cron expression (`minute hour day-of-month month day-of-week`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CronExpr {
    pub(in crate::model::schedule) minutes: Vec<bool>, // 0..=59 (len 60)
    pub(in crate::model::schedule) hours: Vec<bool>,   // 0..=23 (len 24)
    pub(in crate::model::schedule) doms: Vec<bool>,    // 1..=31 (len 32, index 0 unused)
    pub(in crate::model::schedule) months: Vec<bool>,  // 1..=12 (len 13, index 0 unused)
    pub(in crate::model::schedule) dows: Vec<bool>,    // 0..=6  (len 7, 0 = Sunday)
    pub(in crate::model::schedule) dom_wildcard: bool,
    pub(in crate::model::schedule) dow_wildcard: bool,
}
