//! Subscription quota retrieval for Antigravity CLI (`agy -p /usage --output-format json`).
//!
//! ACP v1 does not expose subscription rate limits. `agy -p /usage --output-format json` fetches
//! the 5-hour and weekly quota pools in ~3 seconds with `num_turns: 0` and without persisting a
//! conversation. **Never** run it while signed out — it blocks waiting for interactive login.

use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use flux_agent::types::parse_time;
use flux_agent::{LimitGroup, LimitStatus, LimitWindow, ProxyConfig, RateLimits};
use serde_json::Value;

use crate::services::cli::run_capture;

/// Hard timeout for `agy -p /usage --output-format json`.
const USAGE_TIMEOUT: Duration = Duration::from_secs(15);

/// Fetches Gemini subscription quotas via `agy -p /usage --output-format json`.
///
/// Callers must verify authentication first (e.g. via `session/list` or inside a live session).
pub fn fetch_agy_usage(
    executable: &Path,
    proxy: &ProxyConfig,
) -> Result<Option<RateLimits>, String> {
    let output = run_capture(
        executable,
        &["-p", "/usage", "--output-format", "json"],
        proxy,
        USAGE_TIMEOUT,
    )?;
    if !output.success {
        let detail = output
            .stderr
            .lines()
            .chain(output.stdout.lines())
            .map(str::trim)
            .find(|line| !line.is_empty())
            .unwrap_or("usage command failed");
        return Err(detail.to_string());
    }
    Ok(parse_agy_usage_json(&output.stdout))
}

/// Parses the JSON output of `agy -p /usage --output-format json` into [`RateLimits`].
pub fn parse_agy_usage_json(text: &str) -> Option<RateLimits> {
    let value: Value = serde_json::from_str(text.trim()).ok()?;
    let groups_raw = value["command"]["data"]["groups"].as_array()?;
    let mut groups = Vec::new();
    for group in groups_raw {
        let name = group["name"]
            .as_str()
            .unwrap_or_default()
            .trim()
            .to_string();
        if name.is_empty() {
            continue;
        }
        let description = group["description"]
            .as_str()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        let mut five_hour = None;
        let mut seven_day = None;
        for bucket in group["buckets"].as_array().into_iter().flatten() {
            let Some(window) = parse_bucket(bucket) else {
                continue;
            };
            match bucket["window"].as_str().unwrap_or_default() {
                "5h" | "five_hour" => five_hour = Some(window),
                "weekly" | "7d" | "seven_day" => seven_day = Some(window),
                _ => {}
            }
        }
        groups.push(LimitGroup {
            name,
            description,
            five_hour,
            seven_day,
        });
    }
    if groups.is_empty() {
        return None;
    }

    // Primary pool for compact status-bar display: prefer the Gemini group, else the first group.
    let primary = groups
        .iter()
        .find(|group| group.name.to_ascii_lowercase().contains("gemini"))
        .unwrap_or(&groups[0]);
    let five_hour = primary.five_hour;
    let seven_day = primary.seven_day;

    let max_util = [five_hour, seven_day]
        .into_iter()
        .flatten()
        .map(|w| w.utilization)
        .fold(0.0_f32, f32::max);
    let status = if max_util >= 0.999 {
        LimitStatus::Rejected
    } else if max_util >= 0.8 {
        LimitStatus::Warning
    } else {
        LimitStatus::Allowed
    };

    Some(RateLimits {
        status,
        five_hour,
        seven_day,
        groups,
    })
}

fn parse_bucket(bucket: &Value) -> Option<LimitWindow> {
    let remaining = bucket["remaining_fraction"].as_f64()? as f32;
    let utilization = (1.0 - remaining).clamp(0.0, 1.0);
    let resets_at = bucket["reset_time"]
        .as_str()
        .and_then(parse_time)
        .filter(|time| *time > UNIX_EPOCH)
        .unwrap_or(UNIX_EPOCH);
    Some(LimitWindow {
        utilization,
        resets_at,
    })
}

/// Returns true when a parsed [`LimitWindow`] has a real future/non-epoch reset timestamp.
pub fn has_active_reset(window: &LimitWindow) -> bool {
    window.resets_at > UNIX_EPOCH
}

/// Convenience helper for converting a remaining fraction to used utilization.
#[allow(dead_code)]
fn _epoch_placeholder() -> SystemTime {
    UNIX_EPOCH
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_recorded_07b_usage_fixture() {
        let fixture = include_str!("../../tests/fixtures/07b_usage.json");
        let limits = parse_agy_usage_json(fixture).expect("fixture should parse");
        assert_eq!(limits.status, LimitStatus::Allowed);
        assert_eq!(limits.groups.len(), 2);
        assert_eq!(limits.groups[0].name, "Gemini Models");
        assert_eq!(limits.groups[1].name, "Claude and GPT models");

        let five_h = limits.five_hour.expect("5h bucket");
        assert!((five_h.utilization - (1.0 - 0.695_775_7)).abs() < 0.001);
        assert!(has_active_reset(&five_h));

        let weekly = limits.seven_day.expect("weekly bucket");
        assert!((weekly.utilization - (1.0 - 0.921_916_66)).abs() < 0.001);
        assert!(has_active_reset(&weekly));

        // Unused 3p group has utilization 0.0 and epoch reset time.
        let third_party = &limits.groups[1];
        let tp_5h = third_party.five_hour.expect("3p 5h");
        assert!((tp_5h.utilization - 0.0).abs() < 0.001);
        assert!(!has_active_reset(&tp_5h));
    }

    #[test]
    fn reports_warning_and_rejected_statuses() {
        let warn_json = r#"{
            "command": { "name": "usage", "data": { "groups": [{
                "name": "Gemini Models",
                "buckets": [{ "window": "5h", "remaining_fraction": 0.15, "reset_time": "2026-11-30T15:00:00Z" }]
            }]}}
        }"#;
        assert_eq!(
            parse_agy_usage_json(warn_json).unwrap().status,
            LimitStatus::Warning
        );

        let rej_json = r#"{
            "command": { "name": "usage", "data": { "groups": [{
                "name": "Gemini Models",
                "buckets": [{ "window": "5h", "remaining_fraction": 0.0, "reset_time": "2026-11-30T15:00:00Z" }]
            }]}}
        }"#;
        assert_eq!(
            parse_agy_usage_json(rej_json).unwrap().status,
            LimitStatus::Rejected
        );
    }
}
