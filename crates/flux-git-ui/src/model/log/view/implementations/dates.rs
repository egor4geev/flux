//! Dates: the local offset, days, a day's text, a commit's time.

use flux_base::i18n::trf;

// --- Dates ---

/// The local time zone's offset from UTC at a moment, in seconds.
pub fn local_offset(time: i64) -> i64 {
    i64::from(flux_platform::time::local_utc_offset(time))
}

/// Days since 1970-01-01 → (year, month, day) (Howard Hinnant's civil_from_days).
fn civil(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// (year, month, day) → days since 1970-01-01.
fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let m = m as i64;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// "2025-03-14" of a local time (seconds, already shifted to the local zone).
pub(crate) fn format_day(local: i64) -> String {
    let (y, m, d) = civil(local.div_euclid(86_400));
    format!("{y:04}-{m:02}-{d:02}")
}

/// "2025-03-14" → the start of that day as seconds (in the local zone's terms, not shifted).
pub(crate) fn parse_day(text: &str) -> Option<i64> {
    let mut parts = text.split('-');
    let y: i64 = parts.next()?.trim().parse().ok()?;
    let m: u32 = parts.next()?.trim().parse().ok()?;
    let d: u32 = parts.next()?.trim().parse().ok()?;
    if parts.next().is_some() || !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    Some(days_from_civil(y, m, d) * 86_400)
}

/// "Today 14:05", "Yesterday 09:30"; `None` — an earlier day.
fn near(now: i64, time: i64) -> Option<String> {
    let local = time + local_offset(time);
    let today = (now + local_offset(now)).div_euclid(86_400);
    match today - local.div_euclid(86_400) {
        0 => Some(trf("Today {0}", &[&clock(local)])),
        1 => Some(trf("Yesterday {0}", &[&clock(local)])),
        _ => None,
    }
}

/// "14:05" of a local time.
fn clock(local: i64) -> String {
    let minutes = local.rem_euclid(86_400) / 60;
    format!("{:02}:{:02}", minutes / 60, minutes % 60)
}

/// "14 Mar 2025" of a local time.
fn short_date(local: i64) -> String {
    let (year, month, day) = civil(local.div_euclid(86_400));
    let words = match month {
        1 => "{0} Jan {1}",
        2 => "{0} Feb {1}",
        3 => "{0} Mar {1}",
        4 => "{0} Apr {1}",
        5 => "{0} May {1}",
        6 => "{0} Jun {1}",
        7 => "{0} Jul {1}",
        8 => "{0} Aug {1}",
        9 => "{0} Sep {1}",
        10 => "{0} Oct {1}",
        11 => "{0} Nov {1}",
        _ => "{0} Dec {1}",
    };
    trf(words, &[&day, &year])
}

/// A commit's date in a list: "Today 14:05", "Yesterday 09:30", "14 Mar 2025".
pub fn format_time(now: i64, time: i64) -> String {
    near(now, time).unwrap_or_else(|| short_date(time + local_offset(time)))
}

/// A commit's date in its details: "Today 14:05", "14 Mar 2025, 10:00".
pub(crate) fn format_full_time(now: i64, time: i64) -> String {
    near(now, time).unwrap_or_else(|| {
        let local = time + local_offset(time);
        format!("{}, {}", short_date(local), clock(local))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn days_round_trip() {
        for (y, m, d) in [(1970, 1, 1), (2000, 2, 29), (2025, 12, 31), (2026, 10, 9)] {
            let days = days_from_civil(y, m, d);
            assert_eq!(civil(days), (y, m, d));
        }
        assert_eq!(days_from_civil(1970, 1, 2), 1);
    }

    #[test]
    fn dates_parse_and_format() {
        let day = parse_day("2025-03-14").unwrap();
        assert_eq!(format_day(day), "2025-03-14");
        assert_eq!(parse_day("2025-13-01"), None);
        assert_eq!(parse_day("yesterday"), None);
    }

    #[test]
    fn near_days_have_words_and_the_rest_a_date() {
        // Noon, so that the zone doesn't move the day.
        let noon = |text| {
            let day = parse_day(text).unwrap() + 43_200;
            day - local_offset(day)
        };
        let now = noon("2026-12-24");
        assert_eq!(format_time(now, now), trf("Today {0}", &[&"12:00"]));
        let yesterday = noon("2026-12-23");
        assert_eq!(
            format_time(now, yesterday),
            trf("Yesterday {0}", &[&"12:00"])
        );
        let date = trf("{0} Mar {1}", &[&14, &2025]);
        assert_eq!(format_time(now, noon("2025-03-14")), date);
        assert_eq!(
            format_full_time(now, noon("2025-03-14")),
            format!("{date}, 12:00")
        );
    }
}
