use crate::api::Clock;
use crate::model::schedule::{CronExpr, parse_field};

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
