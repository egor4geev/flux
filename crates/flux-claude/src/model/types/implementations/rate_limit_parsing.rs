//! The usage limits of the CLI's JSON: from a rate limit event and from `get_usage`.

use std::time::{Duration, UNIX_EPOCH};

use serde_json::Value;

use crate::model::types::{LimitStatus, LimitWindow, RateLimits, parse_time};

/// Parses `rate_limit_event.rate_limit_info` (fractions and epoch seconds).
pub fn rate_limits_from_event(info: &Value) -> RateLimits {
    let window = |name: &str| {
        let window = &info["unifiedWindows"][name];
        Some(LimitWindow {
            utilization: window["utilization"].as_f64()? as f32,
            resets_at: UNIX_EPOCH + Duration::from_secs(window["resetsAt"].as_u64()?),
        })
    };
    RateLimits {
        status: match info["status"].as_str() {
            Some("allowed_warning") => LimitStatus::Warning,
            Some("rejected") => LimitStatus::Rejected,
            _ => LimitStatus::Allowed,
        },
        five_hour: window("five_hour"),
        seven_day: window("seven_day"),
        groups: Vec::new(),
    }
}

/// Parses the answer of `get_usage` (percents 0–100 and ISO 8601 reset times).
pub fn rate_limits_from_usage(response: &Value) -> Option<RateLimits> {
    let limits = response
        .get("rate_limits")
        .filter(|limits| !limits.is_null())?;
    let window = |name: &str| {
        let window = &limits[name];
        Some(LimitWindow {
            utilization: (window["utilization"].as_f64()? / 100.) as f32,
            resets_at: parse_time(window["resets_at"].as_str()?)?,
        })
    };
    let (five_hour, seven_day) = (window("five_hour"), window("seven_day"));
    if five_hour.is_none() && seven_day.is_none() {
        return None;
    }
    let full = [&five_hour, &seven_day]
        .iter()
        .any(|window| window.is_some_and(|window| window.utilization >= 1.));
    Some(RateLimits {
        status: if full {
            LimitStatus::Rejected
        } else {
            LimitStatus::Allowed
        },
        five_hour,
        seven_day,
        groups: Vec::new(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn times_parse_with_zones_and_fractions() {
        let at = |text| {
            parse_time(text)
                .unwrap()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_secs()
        };
        assert_eq!(at("1970-01-01T00:00:00Z"), 0);
        assert_eq!(at("2026-10-10T01:10:00Z"), 1_791_594_600);
        assert_eq!(at("2026-10-10T04:10:00.5+03:00"), 1_791_594_600);
        assert_eq!(at("2026-10-09T20:10:00-05:00"), 1_791_594_600);
        assert!(parse_time("yesterday").is_none());
    }

    #[test]
    fn usage_limits_come_in_percents() {
        let response = json!({ "rate_limits": {
            "five_hour": { "utilization": 12, "resets_at": "2026-10-10T01:10:00Z" },
            "seven_day": { "utilization": 49.5, "resets_at": "2026-10-14T00:00:00Z" },
        }});
        let limits = rate_limits_from_usage(&response).unwrap();
        assert!((limits.five_hour.unwrap().utilization - 0.12).abs() < 1e-6);
        assert!((limits.seven_day.unwrap().utilization - 0.495).abs() < 1e-6);
        assert_eq!(limits.status, LimitStatus::Allowed);
        assert!(rate_limits_from_usage(&json!({ "rate_limits": null })).is_none());
    }
}
