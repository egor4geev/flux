//! Calendar math, relative dates, date-group buckets, and "data as of …" freshness labels.

use std::time::{SystemTime, UNIX_EPOCH};

use flux_base::i18n::{Lang, lang, tr, trf, trn};

use crate::api::gallery::GalleryWhenFilter;
use crate::model::enums::gallery_date_group::GalleryDateGroup;
use crate::model::structs::gallery_data_freshness::GalleryDataFreshness;

const SECONDS_PER_DAY: i64 = 86_400;
/// Data older than this many calendar days gets a subtle stale indicator (amber dot, never red).
const STALE_DATA_DAYS: i64 = 3;

/// Current UTC Unix timestamp in seconds.
pub fn now_unix_seconds() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64)
}

/// Local timezone offset in seconds at `unix_secs`.
pub fn local_offset(unix_secs: i64) -> i64 {
    i64::from(flux_platform::time::local_utc_offset(unix_secs))
}

/// Local calendar day index (days since 1970-01-01 in local time).
pub fn local_day(unix_secs: i64) -> i64 {
    (unix_secs + local_offset(unix_secs)).div_euclid(SECONDS_PER_DAY)
}

/// Days since 1970-01-01 → `(year, month 1..=12, day 1..=31)` (Howard Hinnant's algorithm).
pub fn civil_from_days(days: i64) -> (i64, u32, u32) {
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

/// Calendar days elapsed between `unix_secs` and `now_unix` (`0` = today, `1` = yesterday).
pub fn day_diff(unix_secs: i64, now_unix: i64) -> i64 {
    local_day(now_unix) - local_day(unix_secs)
}

/// Formats a saved/opened timestamp for cards and table cells: `"today"`, `"yesterday"`, `"24 Dec"`,
/// or `"24 Dec 2025"` when from another year.
pub fn format_date(unix_secs: i64, now_unix: i64) -> String {
    let diff = day_diff(unix_secs, now_unix);
    if diff == 0 {
        return tr("today").to_string();
    }
    if diff == 1 {
        return tr("yesterday").to_string();
    }
    let (now_year, _, _) = civil_from_days(local_day(now_unix));
    let (year, month, day) = civil_from_days(local_day(unix_secs));
    format_day_month(year, month, day, now_year)
}

fn format_day_month(year: i64, month: u32, day: u32, now_year: i64) -> String {
    if year == now_year {
        match month {
            1 => trf("{0} Jan", &[&day]),
            2 => trf("{0} Feb", &[&day]),
            3 => trf("{0} Mar", &[&day]),
            4 => trf("{0} Apr", &[&day]),
            5 => trf("{0} May", &[&day]),
            6 => trf("{0} Jun", &[&day]),
            7 => trf("{0} Jul", &[&day]),
            8 => trf("{0} Aug", &[&day]),
            9 => trf("{0} Sep", &[&day]),
            10 => trf("{0} Oct", &[&day]),
            11 => trf("{0} Nov", &[&day]),
            _ => trf("{0} Dec", &[&day]),
        }
    } else {
        match month {
            1 => trf("{0} Jan {1}", &[&day, &year]),
            2 => trf("{0} Feb {1}", &[&day, &year]),
            3 => trf("{0} Mar {1}", &[&day, &year]),
            4 => trf("{0} Apr {1}", &[&day, &year]),
            5 => trf("{0} May {1}", &[&day, &year]),
            6 => trf("{0} Jun {1}", &[&day, &year]),
            7 => trf("{0} Jul {1}", &[&day, &year]),
            8 => trf("{0} Aug {1}", &[&day, &year]),
            9 => trf("{0} Sep {1}", &[&day, &year]),
            10 => trf("{0} Oct {1}", &[&day, &year]),
            11 => trf("{0} Nov {1}", &[&day, &year]),
            _ => trf("{0} Dec {1}", &[&day, &year]),
        }
    }
}

/// Computes the "data as of …" label and staleness flag for an optional `data_at_unix`.
pub fn data_freshness(data_at_unix: Option<i64>, now_unix: i64) -> Option<GalleryDataFreshness> {
    let ts = data_at_unix?;
    let diff = day_diff(ts, now_unix);
    let short_label = format_date(ts, now_unix);
    let label = if diff == 0 {
        tr("data as of today").to_string()
    } else if diff == 1 {
        tr("data as of yesterday").to_string()
    } else {
        trf("data as of {0}", &[&short_label])
    };
    Some(GalleryDataFreshness {
        label,
        short_label,
        stale: diff >= STALE_DATA_DAYS,
    })
}

/// Wall cards hide the data row when both the board and its data are from today (matches prototype).
pub fn show_data_row(saved_at_unix: i64, data_at_unix: Option<i64>, now_unix: i64) -> bool {
    let Some(data_ts) = data_at_unix else {
        return false;
    };
    !(day_diff(data_ts, now_unix) == 0 && day_diff(saved_at_unix, now_unix) == 0)
}

/// Whether `saved_at_unix` matches the selected When filter.
pub fn matches_when(saved_at_unix: i64, when: GalleryWhenFilter, now_unix: i64) -> bool {
    let diff = day_diff(saved_at_unix, now_unix);
    let (now_y, now_m, _) = civil_from_days(local_day(now_unix));
    let (y, m, _) = civil_from_days(local_day(saved_at_unix));
    let same_month = y == now_y && m == now_m;
    match when {
        GalleryWhenFilter::Today => diff <= 0,
        GalleryWhenFilter::Week => diff <= 6,
        GalleryWhenFilter::Month => same_month,
        GalleryWhenFilter::Older => !same_month,
    }
}

/// Wall date-section bucket for a board saved at `saved_at_unix`.
pub fn date_group(saved_at_unix: i64, now_unix: i64) -> GalleryDateGroup {
    let diff = day_diff(saved_at_unix, now_unix);
    if diff <= 0 {
        return GalleryDateGroup::Today;
    }
    if diff <= 6 {
        return GalleryDateGroup::ThisWeek;
    }
    let (now_y, now_m, _) = civil_from_days(local_day(now_unix));
    let (year, month, _) = civil_from_days(local_day(saved_at_unix));
    if year == now_y && month == now_m {
        GalleryDateGroup::EarlierInMonth { year, month }
    } else {
        GalleryDateGroup::Month { year, month }
    }
}

/// Localized heading for a [`GalleryDateGroup`].
pub fn date_group_label(group: GalleryDateGroup, now_unix: i64) -> String {
    let (now_y, _, _) = civil_from_days(local_day(now_unix));
    match group {
        GalleryDateGroup::Today => tr("Today").to_string(),
        GalleryDateGroup::ThisWeek => tr("This week").to_string(),
        GalleryDateGroup::EarlierInMonth { month, .. } => earlier_in_month(month).to_string(),
        GalleryDateGroup::Month { year, month } => {
            let name = nominative_month(month);
            if year == now_y {
                name.to_string()
            } else {
                format!("{name} {year}")
            }
        }
    }
}

fn earlier_in_month(month: u32) -> &'static str {
    match month {
        1 => tr("Earlier in January"),
        2 => tr("Earlier in February"),
        3 => tr("Earlier in March"),
        4 => tr("Earlier in April"),
        5 => tr("Earlier in May"),
        6 => tr("Earlier in June"),
        7 => tr("Earlier in July"),
        8 => tr("Earlier in August"),
        9 => tr("Earlier in September"),
        10 => tr("Earlier in October"),
        11 => tr("Earlier in November"),
        _ => tr("Earlier in December"),
    }
}

/// Standalone nominative month name for section headers ("November" / "Ноябрь").
fn nominative_month(month: u32) -> &'static str {
    if lang() == Lang::En {
        return match month {
            1 => "January",
            2 => "February",
            3 => "March",
            4 => "April",
            5 => "May",
            6 => "June",
            7 => "July",
            8 => "August",
            9 => "September",
            10 => "October",
            11 => "November",
            _ => "December",
        };
    }
    match month {
        1 => tr("Month: January"),
        2 => tr("Month: February"),
        3 => tr("Month: March"),
        4 => tr("Month: April"),
        5 => tr("Month: May"),
        6 => tr("Month: June"),
        7 => tr("Month: July"),
        8 => tr("Month: August"),
        9 => tr("Month: September"),
        10 => tr("Month: October"),
        11 => tr("Month: November"),
        _ => tr("Month: December"),
    }
}

/// Pluralized board count label (`"16 boards"` / `"16 досок"`, `"2 boards"` / `"2 доски"`).
pub fn board_count_label(count: usize) -> String {
    trn(count, "{n} board", "{n} boards")
}

/// Localized label for a [`GalleryWhenFilter`] chip.
pub fn when_filter_label(when: GalleryWhenFilter) -> &'static str {
    match when {
        GalleryWhenFilter::Today => tr("Today"),
        GalleryWhenFilter::Week => tr("This week"),
        GalleryWhenFilter::Month => tr("This month"),
        GalleryWhenFilter::Older => tr("Earlier"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn noon_utc(days_since_epoch: i64) -> i64 {
        let local_noon = days_since_epoch * SECONDS_PER_DAY + 43_200;
        local_noon - local_offset(local_noon)
    }

    #[test]
    fn civil_calendar_handles_leap_years_and_december_2026() {
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(11_016), (2000, 2, 29));
        // 2026-12-26 is day 20813 since 1970-01-01.
        assert_eq!(civil_from_days(20_813), (2026, 12, 26));
    }

    #[test]
    fn date_groups_and_when_filters_partition_dates_cleanly() {
        let now = noon_utc(20_813); // 2026-12-26
        let today = now - 3600;
        let three_days = noon_utc(20_810); // 2026-12-23
        let earlier_dec = noon_utc(20_800); // 2026-12-13
        let nov = noon_utc(20_780); // 2026-11-23

        assert_eq!(date_group(today, now), GalleryDateGroup::Today);
        assert_eq!(date_group(three_days, now), GalleryDateGroup::ThisWeek);
        assert_eq!(
            date_group(earlier_dec, now),
            GalleryDateGroup::EarlierInMonth {
                year: 2026,
                month: 12
            }
        );
        assert_eq!(
            date_group(nov, now),
            GalleryDateGroup::Month {
                year: 2026,
                month: 11
            }
        );

        assert!(matches_when(today, GalleryWhenFilter::Today, now));
        assert!(!matches_when(three_days, GalleryWhenFilter::Today, now));
        assert!(matches_when(three_days, GalleryWhenFilter::Week, now));
        assert!(matches_when(earlier_dec, GalleryWhenFilter::Month, now));
        assert!(!matches_when(nov, GalleryWhenFilter::Month, now));
        assert!(matches_when(nov, GalleryWhenFilter::Older, now));
    }

    #[test]
    fn data_freshness_marks_three_days_as_stale_and_hides_fresh_today_pair() {
        let now = noon_utc(20_813);
        let yesterday = noon_utc(20_812);
        let three_days = noon_utc(20_810);

        assert!(!show_data_row(now, Some(now), now));
        assert!(show_data_row(now, Some(yesterday), now));
        assert!(!show_data_row(now, None, now));

        let fresh = data_freshness(Some(yesterday), now).unwrap();
        assert!(!fresh.stale);
        let stale = data_freshness(Some(three_days), now).unwrap();
        assert!(stale.stale);
    }

    #[test]
    fn this_week_filter_matches_date_group_seven_day_window() {
        let now = noon_utc(20_813); // 2026-12-26
        let six_days_ago = noon_utc(20_807); // 2026-12-20 (diff == 6)
        let seven_days_ago = noon_utc(20_806); // 2026-12-19 (diff == 7)

        assert_eq!(date_group(six_days_ago, now), GalleryDateGroup::ThisWeek);
        assert!(matches_when(six_days_ago, GalleryWhenFilter::Week, now));

        assert_ne!(date_group(seven_days_ago, now), GalleryDateGroup::ThisWeek);
        assert!(!matches_when(seven_days_ago, GalleryWhenFilter::Week, now));
    }

    #[test]
    fn board_count_label_formats_counts_via_trn() {
        assert!(!board_count_label(0).is_empty());
        assert!(board_count_label(1).starts_with("1 "));
        assert!(board_count_label(2).starts_with("2 "));
        assert!(board_count_label(5).starts_with("5 "));
        assert!(board_count_label(21).starts_with("21 "));
    }
}
