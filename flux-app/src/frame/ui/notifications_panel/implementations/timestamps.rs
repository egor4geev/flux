use std::time::{SystemTime, UNIX_EPOCH};

use crate::i18n::trf;

pub(in crate::frame::ui::notifications_panel) fn format_time(
    at: SystemTime,
    now: SystemTime,
) -> String {
    let seconds = |time: SystemTime| {
        time.duration_since(UNIX_EPOCH)
            .map_or(0, |since| since.as_secs() as i64)
    };
    let local = |seconds: i64| seconds + crate::git::log::local_offset(seconds);
    time_label(local(seconds(at)), local(seconds(now)))
}

/// [`format_time`] on local seconds since the epoch.
fn time_label(at: i64, now: i64) -> String {
    let minutes = at.rem_euclid(86_400) / 60;
    let clock = format!("{:02}:{:02}", minutes / 60, minutes % 60);
    let day = at.div_euclid(86_400);
    let today = now.div_euclid(86_400);
    if day == today {
        clock
    } else if day + 1 == today {
        trf("Yesterday {0}", &[&clock])
    } else {
        format!("{} {clock}", crate::editor::blame::date(at))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_are_today_yesterday_or_dated() {
        // 2026-10-09 10:42:05 and the same day later.
        let at = 1_791_542_525;
        assert_eq!(time_label(at, at + 3_600), "10:42");
        assert_eq!(time_label(at, at + 86_400), "Yesterday 10:42");
        assert_eq!(time_label(at, at + 3 * 86_400), "2026-10-09 10:42");
    }
}
