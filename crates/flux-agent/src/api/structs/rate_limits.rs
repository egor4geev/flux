use crate::{LimitGroup, LimitStatus, LimitWindow};

/// Subscription rate limits for an agent.
///
/// Primary windows (`five_hour` and `seven_day`) represent the active/default quota group for
/// compact status-bar and console display. Agents with multiple quota groups (such as Gemini's
/// `"Gemini Models"` and `"Claude and GPT models"`) also populate `groups`.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct RateLimits {
    pub status: LimitStatus,
    pub five_hour: Option<LimitWindow>,
    pub seven_day: Option<LimitWindow>,
    pub groups: Vec<LimitGroup>,
}
