use crate::i18n::tr;

/// "1,2 KB" as the file tree's sizes read.
pub(in crate::plugins::ui::conversation::view) fn file_size(bytes: u64) -> String {
    const UNITS: [&str; 4] = ["B", "KB", "MB", "GB"];
    let mut size = bytes as f64;
    let mut unit = 0;
    while size >= 1024. && unit + 1 < UNITS.len() {
        size /= 1024.;
        unit += 1;
    }
    let number = if unit == 0 || size >= 10. {
        format!("{}", size.round() as u64)
    } else {
        format!("{size:.1}")
    };
    format!("{number} {}", tr(UNITS[unit]))
}

pub(in crate::plugins::ui::conversation::view) fn unix_now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| since.as_secs() as i64)
}

/// Seconds since the epoch in the local time zone.
pub(in crate::plugins::ui::conversation) fn local_seconds(utc: i64) -> i64 {
    utc + crate::git::log::local_offset(utc)
}

/// Year, month, day of a day number since 1970-01-01 (Howard Hinnant's `civil_from_days`).
pub(in crate::plugins::ui::conversation) fn civil_date(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let year = yoe + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn days_and_sizes_read_as_people_write_them() {
        assert_eq!(civil_date(0), (1970, 1, 1));
        assert_eq!(civil_date(20_774), (2026, 11, 17));
        assert_eq!(file_size(1200), "1.2 KB");
        assert_eq!(file_size(512), "512 B");
    }
}
