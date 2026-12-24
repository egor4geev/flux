use flux_agent::{LimitWindow, RateLimits};

use crate::{LimitLevel, limit_level};

/// The window an agent's line of limits shows, and whether it is the week's: the five hours, unless
/// the week runs out first — it is then what stops the agent.
pub(crate) fn shown_window(limits: &RateLimits) -> Option<(LimitWindow, bool)> {
    match (limits.five_hour, limits.seven_day) {
        (Some(hours), Some(week)) => {
            let week_first = limit_level(week.utilization) != LimitLevel::Normal
                && week.utilization > hours.utilization;
            Some(if week_first {
                (week, true)
            } else {
                (hours, false)
            })
        }
        (Some(hours), None) => Some((hours, false)),
        (None, week) => week.map(|week| (week, true)),
    }
}

#[cfg(test)]
mod tests {
    use std::time::SystemTime;

    use flux_agent::LimitStatus;

    use super::*;

    #[test]
    fn the_week_shows_once_it_runs_out_first() {
        let window = |utilization| LimitWindow {
            utilization,
            resets_at: SystemTime::UNIX_EPOCH,
        };
        let shown = |hours: Option<f32>, week: Option<f32>| {
            shown_window(&RateLimits {
                status: LimitStatus::Allowed,
                five_hour: hours.map(window),
                seven_day: week.map(window),
                groups: Vec::new(),
            })
            .map(|(window, week)| (window.utilization, week))
        };
        assert_eq!(shown(Some(0.12), Some(0.49)), Some((0.12, false)));
        assert_eq!(shown(Some(0.1), Some(0.97)), Some((0.97, true)));
        assert_eq!(shown(Some(0.99), Some(0.97)), Some((0.99, false)));
        assert_eq!(shown(None, Some(0.2)), Some((0.2, true)));
        assert_eq!(shown(None, None), None);
    }
}
