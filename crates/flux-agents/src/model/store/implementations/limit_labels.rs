use std::time::SystemTime;

use flux_agent::RateLimits;

use crate::api::LimitLevel;
use flux_base::i18n::trf;

pub fn limit_level(utilization: f32) -> LimitLevel {
    if utilization >= 0.95 {
        LimitLevel::Critical
    } else if utilization >= 0.8 {
        LimitLevel::Warning
    } else {
        LimitLevel::Normal
    }
}

/// A limit window's share in percent, as the CLI's `/usage` rounds it.
pub fn percent(utilization: f32) -> u32 {
    (utilization.clamp(0., 1.) * 100.).round() as u32
}

/// When a limit window resets, relative to `now`: "in 3 h 12 min", "in 4 days".
pub fn resets_in(at: SystemTime, now: SystemTime) -> String {
    let left = at.duration_since(now).unwrap_or_default().as_secs();
    let minutes = left.div_ceil(60);
    if minutes < 60 {
        return trf("in {0} min", &[&minutes.max(1)]);
    }
    let hours = minutes / 60;
    if hours < 48 {
        let rest = minutes % 60;
        return if rest == 0 {
            trf("in {0} h", &[&hours])
        } else {
            trf("in {0} h {1} min", &[&hours, &rest])
        };
    }
    trf("in {0} days", &[&hours.div_ceil(24)])
}

/// When an agent whose limit is used up can work again: the last of its full windows to reset.
/// `None` while no window is full; one that has reset since doesn't count.
pub fn spent_until(limits: &RateLimits, now: SystemTime) -> Option<SystemTime> {
    [limits.five_hour, limits.seven_day]
        .into_iter()
        .flatten()
        .filter(|window| window.utilization >= 1. && window.resets_at > now)
        .map(|window| window.resets_at)
        .max()
}

/// Shortens in the middle: "start…end".
pub fn shorten(text: &str, max_chars: usize) -> String {
    let count = text.chars().count();
    if count <= max_chars {
        return text.to_string();
    }
    let keep = max_chars.saturating_sub(1);
    let head = keep.div_ceil(2);
    let tail = keep - head;
    let start: String = text.chars().take(head).collect();
    let end: String = text.chars().skip(count - tail).collect();
    format!("{start}…{end}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn long_titles_shorten_in_the_middle() {
        assert_eq!(shorten("fix tests", 24), "fix tests");
        let long = "Fix the failing lexer tests in the parser crate";
        let short = shorten(long, 24);
        assert_eq!(short.chars().count(), 24);
        assert!(short.starts_with("Fix the fail"));
        assert!(short.ends_with("arser crate"));
    }

    #[test]
    fn limit_levels_and_percents() {
        assert_eq!(limit_level(0.12), LimitLevel::Normal);
        assert_eq!(limit_level(0.8), LimitLevel::Warning);
        assert_eq!(limit_level(0.95), LimitLevel::Critical);
        assert_eq!(percent(0.494), 49);
        assert_eq!(percent(1.3), 100);
    }

    #[test]
    fn a_spent_limit_ends_with_its_last_full_window() {
        let now = SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000);
        let window = |utilization, left: i64| {
            let resets_at = match left {
                0.. => now + Duration::from_secs(left as u64),
                _ => now - Duration::from_secs(left.unsigned_abs()),
            };
            Some(flux_agent::LimitWindow {
                utilization,
                resets_at,
            })
        };
        let until = |five_hour, seven_day| {
            let limits = RateLimits {
                status: flux_agent::LimitStatus::Rejected,
                five_hour,
                seven_day,
                groups: Vec::new(),
            };
            spent_until(&limits, now).map(|at| at.duration_since(now).unwrap().as_secs())
        };
        assert_eq!(until(window(1., 600), window(0.4, 9000)), Some(600));
        assert_eq!(until(window(1., 600), window(1., 9000)), Some(9000));
        assert_eq!(until(window(0.99, 600), None), None);
        assert_eq!(until(window(1., -5), None), None);
    }

    #[test]
    fn resets_read_in_minutes_hours_days() {
        let now = SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000);
        let at = |seconds| now + Duration::from_secs(seconds);
        assert_eq!(resets_in(at(30), now), "in 1 min");
        assert_eq!(resets_in(at(42 * 60), now), "in 42 min");
        assert_eq!(resets_in(at(3 * 3600), now), "in 3 h");
        assert_eq!(resets_in(at(3 * 3600 + 12 * 60), now), "in 3 h 12 min");
        assert_eq!(resets_in(at(4 * 86400 - 3600), now), "in 4 days");
        assert_eq!(resets_in(now - Duration::from_secs(5), now), "in 1 min");
    }
}
