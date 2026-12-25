use std::time::{SystemTime, UNIX_EPOCH};

use flux_platform::time::{civil, local_utc_offset};

use crate::model::landscape::DayPeriod;
use crate::settings::LandscapeTime;

impl DayPeriod {
    /// The time of day of an hour (0–23).
    pub fn of_hour(hour: u32) -> Self {
        match hour {
            5..9 => DayPeriod::Morning,
            9..17 => DayPeriod::Day,
            17..21 => DayPeriod::Evening,
            _ => DayPeriod::Night,
        }
    }

    /// What `time` means now; by the clock — this computer's, in its current time zone.
    pub fn now(time: LandscapeTime) -> Self {
        match time {
            LandscapeTime::Auto => {
                let seconds = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .map_or(0, |since| since.as_secs() as i64);
                Self::of_local(seconds, local_utc_offset(seconds))
            }
            LandscapeTime::Morning => DayPeriod::Morning,
            LandscapeTime::Day => DayPeriod::Day,
            LandscapeTime::Evening => DayPeriod::Evening,
            LandscapeTime::Night => DayPeriod::Night,
        }
    }

    /// The time of day at `seconds` since 1970 where the clock is `offset` seconds ahead of UTC.
    fn of_local(seconds: i64, offset: i32) -> Self {
        Self::of_hour(civil(seconds + i64::from(offset)).3)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_day_changes_at_five_nine_seventeen_and_twenty_one() {
        let periods: Vec<DayPeriod> = (0..24).map(DayPeriod::of_hour).collect();
        assert!(periods[..5].iter().all(|p| *p == DayPeriod::Night));
        assert!(periods[5..9].iter().all(|p| *p == DayPeriod::Morning));
        assert!(periods[9..17].iter().all(|p| *p == DayPeriod::Day));
        assert!(periods[17..21].iter().all(|p| *p == DayPeriod::Evening));
        assert!(periods[21..].iter().all(|p| *p == DayPeriod::Night));
    }

    #[test]
    fn the_time_zone_moves_the_day() {
        // 2026-10-30 08:59:59 UTC.
        let morning = 1_793_350_799;
        assert_eq!(DayPeriod::of_local(morning, 0), DayPeriod::Morning);
        assert_eq!(DayPeriod::of_local(morning + 1, 0), DayPeriod::Day);
        assert_eq!(DayPeriod::of_local(morning, 10 * 3600), DayPeriod::Evening);
        assert_eq!(DayPeriod::of_local(morning, -5 * 3600), DayPeriod::Night);
        // A chosen time doesn't look at the clock.
        assert_eq!(DayPeriod::now(LandscapeTime::Night), DayPeriod::Night);
    }
}
