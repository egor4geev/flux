use std::time::{SystemTime, UNIX_EPOCH};

use crate::i18n::trf;

/// When the user sent a message: "12:41" today, "Yesterday 12:41", else the date and time.
pub(in crate::agents) fn time_label(at: SystemTime) -> String {
    let seconds = |time: SystemTime| {
        time.duration_since(UNIX_EPOCH)
            .map_or(0, |since| since.as_secs() as i64)
    };
    let local = |seconds: i64| seconds + crate::git::log::local_offset(seconds);
    clock_label(local(seconds(at)), local(seconds(SystemTime::now())))
}

/// [`time_label`] on local seconds since the epoch.
fn clock_label(at: i64, now: i64) -> String {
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

#[test]
fn same_day_clock_omits_date_and_seconds() {
    assert_eq!(clock_label(3661, 86399), "01:01");
}
