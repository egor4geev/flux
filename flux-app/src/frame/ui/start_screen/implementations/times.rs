use std::time::{SystemTime, UNIX_EPOCH};

use flux_platform::time::{civil, local_utc_offset};

use crate::i18n::{tr, trf};

/// When something happened, as short as a list has room for: "Now", "5 min", "14:20",
/// "Yesterday", "23.10".
pub(in crate::frame::ui::start_screen) fn short_time(at: SystemTime) -> String {
    let seconds = |time: SystemTime| {
        time.duration_since(UNIX_EPOCH)
            .map_or(0, |since| since.as_secs() as i64)
    };
    let (now, at) = (seconds(SystemTime::now()), seconds(at));
    short_time_in(
        now + i64::from(local_utc_offset(now)),
        at + i64::from(local_utc_offset(at)),
    )
}

/// [`short_time`] between two moments of the local clock.
fn short_time_in(now: i64, at: i64) -> String {
    let ago = (now - at).max(0);
    if ago < 60 {
        return tr("Now").to_string();
    }
    if ago < 3600 {
        return trf("{0} min", &[&(ago / 60)]);
    }
    let (year, month, day, hour, minute, _) = civil(at);
    match now.div_euclid(86_400) - at.div_euclid(86_400) {
        ..=0 => format!("{hour:02}:{minute:02}"),
        1 => tr("Yesterday").to_string(),
        _ if year == civil(now).0 => format!("{day:02}.{month:02}"),
        _ => format!("{day:02}.{month:02}.{year}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_get_shorter_words_the_nearer_they_are() {
        // 2026-10-30 08:30:45.
        let now = 1_793_349_045;
        let minutes = |minutes: i64| short_time_in(now, now - minutes * 60);
        assert_eq!(minutes(0), tr("Now"));
        assert_eq!(minutes(5), trf("{0} min", &[&5]));
        assert_eq!(minutes(120), "06:30");
        assert_eq!(minutes(10 * 60), tr("Yesterday"));
        assert_eq!(minutes(3 * 24 * 60), "27.10");
        assert_eq!(minutes(400 * 24 * 60), "25.09.2025");
        // A clock set back: not in the future.
        assert_eq!(minutes(-30), tr("Now"));
    }
}
