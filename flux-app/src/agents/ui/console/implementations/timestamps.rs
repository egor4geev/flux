use std::time::SystemTime;

use gpui::{Pixels, Point, point, px};

use crate::agents::history;
use crate::git::log::local_offset;
use crate::i18n::{tr, trf};

/// When a saved session was last active, short for the console's narrow rows: "12 min", "14:05"
/// today, "Yesterday", a weekday within the week, else the date as the history gives it.
pub(in crate::agents::ui::console) fn short_when(now: i64, time: i64) -> String {
    let ago = (now - time).max(0);
    if ago < 60 {
        return tr("just now").to_string();
    }
    if ago < 3600 {
        return trf("{0} min", &[&(ago / 60)]);
    }
    let local = time + local_offset(time);
    let today = (now + local_offset(now)).div_euclid(86_400);
    let day = local.div_euclid(86_400);
    let minutes = local.rem_euclid(86_400) / 60;
    match today - day {
        0 => format!("{:02}:{:02}", minutes / 60, minutes % 60),
        1 => tr("Yesterday").to_string(),
        2..7 => {
            // 1970-01-01 was a Thursday.
            const WEEKDAYS: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
            tr(WEEKDAYS[(day + 3).rem_euclid(7) as usize]).to_string()
        }
        _ => history::when(now, time),
    }
}

/// When a limit resets, short enough to leave its bar room in the narrow island: "until 17:00"
/// today, "until Mon" later in the week (the mockup approved by the author).
pub(in crate::agents::ui::console) fn resets_at(now: i64, at: i64) -> String {
    let local = at + local_offset(at);
    let today = (now + local_offset(now)).div_euclid(86_400);
    let day = local.div_euclid(86_400);
    if day <= today {
        let minutes = local.rem_euclid(86_400) / 60;
        return trf(
            "until {0}",
            &[&format!("{:02}:{:02}", minutes / 60, minutes % 60)],
        );
    }
    // 1970-01-01 was a Thursday.
    const WEEKDAYS: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
    trf(
        "until {0}",
        &[&tr(WEEKDAYS[(day + 3).rem_euclid(7) as usize])],
    )
}

pub(in crate::agents::ui::console) fn seconds(time: SystemTime) -> i64 {
    time.duration_since(SystemTime::UNIX_EPOCH)
        .map_or(0, |since| since.as_secs() as i64)
}

/// When a session last worked, for the second line of an idle one: "12 min ago", "3 h ago",
/// "Yesterday", a weekday, the date.
pub(in crate::agents::ui::console) fn worked_ago(at: SystemTime, now: SystemTime) -> String {
    let (now, at) = (seconds(now), seconds(at));
    let ago = (now - at).max(0);
    if ago < 60 {
        return tr("just now").to_string();
    }
    if ago < 3600 {
        return trf("{0} min ago", &[&(ago / 60)]);
    }
    if ago < 12 * 3600 {
        return trf("{0} h ago", &[&(ago / 3600)]);
    }
    short_when(now, at)
}

/// Where a popup opened from a header button goes: under the button, from the click.
pub(in crate::agents::ui::console) fn under(position: Point<Pixels>) -> Point<Pixels> {
    point(position.x - px(16.), position.y + px(16.))
}
