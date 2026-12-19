use crate::i18n::{tr, trf};
use crate::plugins::model::conversation::view::{civil_date, local_seconds};
use flux_plugin::api::ui::Message;

/// Formats the local clock while building a message footer.
pub(in crate::plugins) fn message_clock(message: &Message) -> String {
    let minutes = local_seconds(message.date).rem_euclid(86_400) / 60;
    format!("{:02}:{:02}", minutes / 60, minutes % 60)
}

/// Formats the local day while building a feed separator.
pub(in crate::plugins) fn day_label(local: i64, now: i64) -> String {
    let (day, today) = (local.div_euclid(86_400), now.div_euclid(86_400));
    if day == today {
        tr("Today").to_string()
    } else if day + 1 == today {
        tr("Yesterday").to_string()
    } else {
        let (year, month, date) = civil_date(day);
        let (this_year, _, _) = civil_date(today);
        let month = month_day(month, date);
        if year == this_year {
            month
        } else {
            format!("{month} {year}")
        }
    }
}

/// A post's views as Telegram's apps write them: "950", "1.2K", "12K", "1.5M".
pub(in crate::plugins) fn short_count(count: u32) -> String {
    let short = |value: f64, unit: &str| {
        let text = if value < 10. {
            format!("{:.1}", (value * 10.).floor() / 10.)
        } else {
            format!("{}", value.floor())
        };
        format!("{}{unit}", text.trim_end_matches(".0"))
    };
    match count {
        0..1_000 => count.to_string(),
        1_000..1_000_000 => short(f64::from(count) / 1e3, "K"),
        _ => short(f64::from(count) / 1e6, "M"),
    }
}

/// "17 November".
fn month_day(month: u32, day: u32) -> String {
    let template = match month {
        1 => "January {0}",
        2 => "February {0}",
        3 => "March {0}",
        4 => "April {0}",
        5 => "May {0}",
        6 => "June {0}",
        7 => "July {0}",
        8 => "August {0}",
        9 => "September {0}",
        10 => "October {0}",
        11 => "November {0}",
        _ => "December {0}",
    };
    trf(template, &[&day])
}

#[cfg(test)]
mod tests {
    use super::super::fixtures;
    use super::*;

    #[test]
    fn views_read_as_short_counts() {
        assert_eq!(short_count(0), "0");
        assert_eq!(short_count(950), "950");
        assert_eq!(short_count(1_000), "1K");
        assert_eq!(short_count(1_249), "1.2K");
        assert_eq!(short_count(12_345), "12K");
        assert_eq!(short_count(999_999), "999K");
        assert_eq!(short_count(1_500_000), "1.5M");
    }

    #[test]
    fn day_labels_follow_local_midnight() {
        assert_eq!(day_label(0, 86_399), tr("Today").to_string());
        assert_eq!(day_label(86_399, 86_400), tr("Yesterday").to_string());
        assert_eq!(
            day_label(0, 366 * 86_400),
            format!("{} 1970", month_day(1, 1))
        );
        assert_eq!(message_clock(&fixtures::message("a", 1, 0)).len(), 5);
    }
}
