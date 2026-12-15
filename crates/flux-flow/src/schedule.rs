//! Built-in timer and 5-field cron schedule evaluation (`flux.timer`, ADR-045 Part 4).
//!
//! Zero external dependencies: evaluates standard 5-field cron expressions (`min hour dom month dow`)
//! and fixed intervals (`interval_mins` / `interval_secs`) in local time via [`Clock::local_datetime`].

use serde_json::Value;

use crate::ports::Clock;

/// Built-in plugin identifier reserved for Flux's native schedule/timer triggers.
pub const TIMER_PLUGIN_ID: &str = "flux.timer";
/// Fixed-interval timer trigger ID (`settings: { "interval_mins": 60 }`).
pub const TIMER_INTERVAL_TRIGGER: &str = "interval";
/// 5-field local-time cron trigger ID (`settings: { "cron": "0 9 * * 1-5" }`).
pub const TIMER_CRON_TRIGGER: &str = "cron";

/// Minimum allowed interval when configured in minutes.
pub const MIN_INTERVAL_MINS: u64 = 1;
/// Minimum allowed interval in seconds (1 minute).
pub const MIN_INTERVAL_SECS: u64 = 60;
/// Maximum allowed interval in seconds (7 days).
pub const MAX_INTERVAL_SECS: u64 = 7 * 86_400;

/// Parsed standard 5-field cron expression (`minute hour day-of-month month day-of-week`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CronExpr {
    minutes: Vec<bool>, // 0..=59 (len 60)
    hours: Vec<bool>,   // 0..=23 (len 24)
    doms: Vec<bool>,    // 1..=31 (len 32, index 0 unused)
    months: Vec<bool>,  // 1..=12 (len 13, index 0 unused)
    dows: Vec<bool>,    // 0..=6  (len 7, 0 = Sunday)
    dom_wildcard: bool,
    dow_wildcard: bool,
}

impl CronExpr {
    /// Parses a standard 5-field cron string (`min hour dom month dow`).
    /// Supports `*`, `*/step`, `N`, `A-B`, `A-B/step`, and comma-separated lists.
    /// In day-of-week, both `0` and `7` represent Sunday.
    pub fn parse(expr: &str) -> Result<Self, String> {
        let fields: Vec<&str> = expr.split_whitespace().collect();
        if fields.len() != 5 {
            return Err(format!(
                "Cron expression must have 5 fields (min hour dom month dow), found {}",
                fields.len()
            ));
        }
        let minutes = parse_field(fields[0], 0, 59, false)?;
        let hours = parse_field(fields[1], 0, 23, false)?;
        let dom_wildcard = fields[2] == "*" || fields[2].starts_with("*/");
        let doms = parse_field(fields[2], 1, 31, false)?;
        let months = parse_field(fields[3], 1, 12, false)?;
        let dow_wildcard = fields[4] == "*" || fields[4].starts_with("*/");
        let dows = parse_field(fields[4], 0, 6, true)?;
        Ok(Self {
            minutes,
            hours,
            doms,
            months,
            dows,
            dom_wildcard,
            dow_wildcard,
        })
    }

    fn matches_day(&self, month: u32, dom: u32, dow: u8) -> bool {
        if !self.months.get(month as usize).copied().unwrap_or(false) {
            return false;
        }
        let dom_ok = self.doms.get(dom as usize).copied().unwrap_or(false);
        let dow_ok = self.dows.get(dow as usize).copied().unwrap_or(false);
        // Standard Vixie cron semantics: when both dom and dow are restricted, either matches.
        match (self.dom_wildcard, self.dow_wildcard) {
            (true, true) => true,
            (false, true) => dom_ok,
            (true, false) => dow_ok,
            (false, false) => dom_ok || dow_ok,
        }
    }

    /// Computes the earliest unix timestamp strictly after `after_unix` matching this cron
    /// expression in the clock's local time (bounded to 366 days ahead).
    pub fn next_after(&self, after_unix: u64, clock: &dyn Clock) -> Option<u64> {
        // Align to the start of the next whole minute strictly after `after_unix`.
        let mut candidate = after_unix
            .saturating_sub(after_unix % 60)
            .saturating_add(60);
        let max_unix = candidate.saturating_add(366 * 86_400);

        while candidate <= max_unix {
            let (_year, month, dom, hour, minute, _sec, dow) = clock.local_datetime(candidate);
            if !self.matches_day(month, dom, dow) {
                // Jump to the start of the next day (subtracting current hour/minute, adding 24h,
                // staying safe across DST by stepping in <= 23h chunks when needed).
                let elapsed_day_secs = u64::from(hour) * 3600 + u64::from(minute) * 60;
                let step = if elapsed_day_secs < 23 * 3600 {
                    (23 * 3600 - elapsed_day_secs).max(60)
                } else {
                    3600
                };
                candidate = candidate.saturating_add(step);
                continue;
            }
            if !self.hours.get(hour as usize).copied().unwrap_or(false) {
                // Jump to the top of the next hour.
                let step = u64::from(60 - minute) * 60;
                candidate = candidate.saturating_add(step.max(60));
                continue;
            }
            if !self.minutes.get(minute as usize).copied().unwrap_or(false) {
                candidate = candidate.saturating_add(60);
                continue;
            }
            return Some(candidate);
        }
        None
    }
}

fn parse_field(raw: &str, min: usize, max: usize, wrap_sunday: bool) -> Result<Vec<bool>, String> {
    let mut table = vec![false; max + 1];
    let mut any = false;
    for part in raw.split(',') {
        let part = part.trim();
        if part.is_empty() {
            return Err(format!("Empty cron item in '{raw}'"));
        }
        let (range_str, step) = match part.split_once('/') {
            Some((lhs, rhs)) => {
                let s = rhs
                    .parse::<usize>()
                    .map_err(|_| format!("Invalid cron step '{rhs}'"))?;
                if s == 0 {
                    return Err("Cron step must be >= 1".into());
                }
                (lhs, s)
            }
            None => (part, 1),
        };

        let (start, end) = if range_str == "*" {
            (min, max)
        } else if let Some((a, b)) = range_str.split_once('-') {
            let a_trimmed = a.trim();
            let b_trimmed = b.trim();
            if wrap_sunday && a_trimmed == "7" && b_trimmed == "7" {
                table[0] = true;
                any = true;
                continue;
            }
            let sa = parse_bound(a_trimmed, min, max, wrap_sunday)?;
            let sb = parse_bound(b_trimmed, min, max, wrap_sunday)?;
            if wrap_sunday && b_trimmed == "7" && sa <= 6 {
                // e.g. `5-7` means Fri, Sat, Sun (5, 6, 0).
                for v in (sa..=6).step_by(step) {
                    table[v] = true;
                    any = true;
                }
                if (7 - sa).is_multiple_of(step) {
                    table[0] = true;
                    any = true;
                }
                continue;
            }
            if sa > sb {
                return Err(format!("Cron range start > end in '{part}'"));
            }
            (sa, sb)
        } else {
            let v = parse_bound(range_str, min, max, wrap_sunday)?;
            if part.contains('/') { (v, max) } else { (v, v) }
        };

        for v in (start..=end).step_by(step) {
            if v <= max {
                table[v] = true;
                any = true;
            }
        }
    }
    if !any {
        return Err(format!("Cron field '{raw}' matches no values"));
    }
    Ok(table)
}

fn parse_bound(token: &str, min: usize, max: usize, wrap_sunday: bool) -> Result<usize, String> {
    let v = token
        .trim()
        .parse::<usize>()
        .map_err(|_| format!("Invalid cron value '{token}'"))?;
    if wrap_sunday && v == 7 {
        return Ok(0);
    }
    if v < min || v > max {
        return Err(format!("Cron value {v} out of range {min}..={max}"));
    }
    Ok(v)
}

/// Validates settings for a `flux.timer` trigger node.
pub fn validate_timer_settings(trigger_id: &str, settings: &Value) -> Result<(), String> {
    match trigger_id {
        TIMER_CRON_TRIGGER => {
            let expr = settings
                .get("cron")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .ok_or_else(|| "Cron schedule expression is required".to_string())?;
            let parsed = CronExpr::parse(expr)?;
            // Reject impossible calendar combinations like `0 0 31 2 *` (Feb 31 never occurs).
            // Check from a leap year (2024-01-01 UTC) so `0 0 29 2 *` still validates cleanly.
            struct UtcProbe;
            impl Clock for UtcProbe {
                fn now_unix_secs(&self) -> u64 {
                    1_704_067_200
                }
                fn local_datetime(&self, unix_secs: u64) -> (i64, u32, u32, u32, u32, u32, u8) {
                    let secs = unix_secs as i64;
                    let (y, m, d, h, min, s) = flux_platform::time::civil(secs);
                    let dow = (secs.div_euclid(86_400) + 4).rem_euclid(7) as u8;
                    (y, m, d, h, min, s, dow)
                }
            }
            if parsed.next_after(1_704_067_200, &UtcProbe).is_none() {
                return Err(format!(
                    "Cron expression '{expr}' never matches any calendar date"
                ));
            }
            Ok(())
        }
        TIMER_INTERVAL_TRIGGER => {
            let period = interval_period_secs(settings)
                .ok_or_else(|| "Interval must be between 1 minute and 7 days".to_string())?;
            if !(MIN_INTERVAL_SECS..=MAX_INTERVAL_SECS).contains(&period) {
                return Err("Interval must be between 1 minute and 7 days".into());
            }
            Ok(())
        }
        other => Err(format!("Unknown timer trigger '{other}'")),
    }
}

/// Extracts interval period in seconds from `flux.timer` `"interval"` trigger settings.
pub fn interval_period_secs(settings: &Value) -> Option<u64> {
    if let Some(val) = settings.get("interval_secs") {
        let secs = val
            .as_u64()
            .or_else(|| val.as_str().and_then(|s| s.trim().parse::<u64>().ok()))?;
        return (MIN_INTERVAL_SECS..=MAX_INTERVAL_SECS)
            .contains(&secs)
            .then_some(secs);
    }
    let val = settings.get("interval_mins")?;
    let mins = val
        .as_u64()
        .or_else(|| val.as_str().and_then(|s| s.trim().parse::<u64>().ok()))?;
    let secs = mins.checked_mul(60)?;
    (MIN_INTERVAL_SECS..=MAX_INTERVAL_SECS)
        .contains(&secs)
        .then_some(secs)
}

/// Computes the next unix timestamp at which a `flux.timer` trigger should fire after `last_fire_unix`.
pub fn next_timer_fire(
    trigger_id: &str,
    settings: &Value,
    last_fire_unix: u64,
    clock: &dyn Clock,
) -> Option<u64> {
    match trigger_id {
        TIMER_INTERVAL_TRIGGER => {
            let period = interval_period_secs(settings)?;
            Some(last_fire_unix.saturating_add(period))
        }
        TIMER_CRON_TRIGGER => {
            let expr = settings.get("cron").and_then(Value::as_str)?;
            let parsed = CronExpr::parse(expr).ok()?;
            parsed.next_after(last_fire_unix, clock)
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    struct UtcClock(u64);

    impl Clock for UtcClock {
        fn now_unix_secs(&self) -> u64 {
            self.0
        }

        fn local_datetime(&self, unix_secs: u64) -> (i64, u32, u32, u32, u32, u32, u8) {
            let secs = unix_secs as i64;
            let (y, m, d, h, min, s) = flux_platform::time::civil(secs);
            let days = secs.div_euclid(86_400);
            let dow = (days + 4).rem_euclid(7) as u8;
            (y, m, d, h, min, s, dow)
        }
    }

    #[test]
    fn interval_timer_computes_next_fire() {
        let clock = UtcClock(1_700_000_000);
        let next = next_timer_fire(
            TIMER_INTERVAL_TRIGGER,
            &json!({ "interval_mins": 30 }),
            1_700_000_000,
            &clock,
        )
        .unwrap();
        assert_eq!(next, 1_700_000_000 + 1800);
    }

    #[test]
    fn cron_every_15_minutes_and_weekday_0900() {
        // 2026-12-07 08:50:00 UTC is a Monday (dow = 1).
        // Let's compute exact timestamp via civil check:
        // 1970-01-01 = Thu(4). 2026-12-05 10:00 UTC = Sat(6), so 2026-12-07 = Mon(1).
        let clock = UtcClock(0);
        // Find a known Monday 08:50 UTC cleanly using civil():
        // 2026-12-07 is day 20794 from 1970-01-01 (verify with civil).
        let mon_0850 = 20_794 * 86_400 + 8 * 3600 + 50 * 60;
        let (y, m, d, h, min, _, dow) = clock.local_datetime(mon_0850);
        assert_eq!((y, m, d, h, min, dow), (2026, 12, 7, 8, 50, 1));

        let q15 = CronExpr::parse("*/15 * * * *").unwrap();
        let next_q15 = q15.next_after(mon_0850, &clock).unwrap();
        assert_eq!(clock.local_datetime(next_q15), (2026, 12, 7, 9, 0, 0, 1));

        // Weekday 09:00 starting Friday 09:01 should jump to Monday 09:00!
        let fri_0901 = (20_794 - 3) * 86_400 + 9 * 3600 + 60;
        assert_eq!(clock.local_datetime(fri_0901).6, 5);
        let wd = CronExpr::parse("0 9 * * 1-5").unwrap();
        let next_wd = wd.next_after(fri_0901, &clock).unwrap();
        assert_eq!(clock.local_datetime(next_wd), (2026, 12, 7, 9, 0, 0, 1));
    }

    #[test]
    fn rejects_invalid_cron_expressions() {
        assert!(CronExpr::parse("* * *").is_err());
        assert!(CronExpr::parse("60 * * * *").is_err());
        assert!(CronExpr::parse("*/0 * * * *").is_err());
        assert!(CronExpr::parse("10-5 * * * *").is_err());
        assert!(validate_timer_settings(TIMER_CRON_TRIGGER, &json!({ "cron": "" })).is_err());
        assert!(
            validate_timer_settings(TIMER_CRON_TRIGGER, &json!({ "cron": "0 9 * * 1-5" })).is_ok()
        );
    }
}
