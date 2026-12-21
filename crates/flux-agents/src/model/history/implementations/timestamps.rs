use std::time::{SystemTime, UNIX_EPOCH};

use flux_base::i18n::{tr, trf};
use flux_git_ui::log::local_offset;

// --- Times ---

pub(crate) fn now_seconds() -> i64 {
    seconds(SystemTime::now())
}

pub(crate) fn seconds(time: SystemTime) -> i64 {
    time.duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs() as i64)
}

/// When a session was last active: "just now", "12 min ago", "Today 14:05", "Yesterday 09:30",
/// "2025-03-14" — the Git log dates its commits the same way.
pub(crate) fn when(now: i64, time: i64) -> String {
    when_in(now, time, local_offset(now), local_offset(time))
}

/// [`when`] with the local zone's offsets (seconds east of UTC) at both moments.
fn when_in(now: i64, time: i64, now_offset: i64, time_offset: i64) -> String {
    let ago = (now - time).max(0);
    if ago < 60 {
        return tr("just now").to_string();
    }
    if ago < 3600 {
        return trf("{0} min ago", &[&(ago / 60)]);
    }
    let local = time + time_offset;
    let today = (now + now_offset).div_euclid(86_400);
    let day = local.div_euclid(86_400);
    let minutes = local.rem_euclid(86_400) / 60;
    let clock = format!("{:02}:{:02}", minutes / 60, minutes % 60);
    match today - day {
        0 => trf("Today {0}", &[&clock]),
        1 => trf("Yesterday {0}", &[&clock]),
        _ => {
            let (y, m, d) = civil(day);
            format!("{y:04}-{m:02}-{d:02}")
        }
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_read_as_the_git_log_dates() {
        // 2026-10-09 12:00 UTC.
        let now = 1_791_547_200;
        assert_eq!(when_in(now, now - 20, 0, 0), "just now");
        assert_eq!(when_in(now, now - 12 * 60, 0, 0), "12 min ago");
        assert_eq!(when_in(now, now - 3 * 3600, 0, 0), "Today 09:00");
        assert_eq!(when_in(now, now - 20 * 3600, 0, 0), "Yesterday 16:00");
        assert_eq!(when_in(now, now - 3 * 86_400, 0, 0), "2026-10-06");
        // The day is the local one: 01:00 in UTC+3 is still "today" there at 12:00 UTC.
        assert_eq!(
            when_in(now, now - 14 * 3600, 3 * 3600, 3 * 3600),
            "Today 01:00"
        );
    }
}
