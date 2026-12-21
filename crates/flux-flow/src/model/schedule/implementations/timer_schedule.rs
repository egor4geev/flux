//! The built-in `flux.timer` triggers: their settings and the next fire time.

use serde_json::Value;

use crate::api::Clock;
use crate::model::schedule::CronExpr;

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
    use super::*;
    use serde_json::json;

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
