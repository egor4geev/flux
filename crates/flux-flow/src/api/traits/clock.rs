use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Time source abstraction so tests run deterministically with zero real sleeps.
pub trait Clock: Send + Sync {
    /// Current wall-clock time as seconds since UNIX epoch.
    fn now_unix_secs(&self) -> u64;

    /// Current wall-clock `SystemTime`.
    fn now_system(&self) -> SystemTime {
        UNIX_EPOCH + Duration::from_secs(self.now_unix_secs())
    }

    /// Local `(hour, minute, second)` corresponding to `unix_secs` (for quiet hours).
    fn local_hms(&self, unix_secs: u64) -> (u8, u8, u8) {
        let (_, _, _, h, m, s, _) = self.local_datetime(unix_secs);
        (h as u8, m as u8, s as u8)
    }

    /// Local `(year, month 1..=12, day 1..=31, hour 0..=23, minute 0..=59, second 0..=59, dow 0=Sun..=6=Sat)`.
    fn local_datetime(&self, unix_secs: u64) -> (i64, u32, u32, u32, u32, u32, u8) {
        let secs_i64 = unix_secs.min(i64::MAX as u64) as i64;
        let offset = i64::from(flux_platform::time::local_utc_offset(secs_i64));
        let local = secs_i64.saturating_add(offset);
        let (y, m, d, h, min, s) = flux_platform::time::civil(local);
        let days = local.div_euclid(86_400);
        let dow = (days + 4).rem_euclid(7) as u8;
        (y, m, d, h, min, s, dow)
    }
}
