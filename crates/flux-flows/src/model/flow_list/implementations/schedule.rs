use flux_flow::{
    Flow, NodeKind, TIMER_CRON_TRIGGER, TIMER_PLUGIN_ID, TriggerConfig, interval_period_secs,
};
use serde_json::Value;

use flux_base::i18n::{tr, trf};

/// When `flow` starts: a timer's schedule, or the event of its first trigger as `event` names it.
pub(crate) fn flow_start_label(flow: &Flow, event: impl Fn(&TriggerConfig) -> String) -> String {
    let trigger = flow.nodes.iter().find_map(|node| match &node.kind {
        NodeKind::Trigger(cfg) => Some(cfg),
        _ => None,
    });
    match trigger {
        None => tr("No trigger").to_string(),
        Some(cfg) if cfg.plugin_id == TIMER_PLUGIN_ID => {
            timer_label(&cfg.trigger_id, &cfg.settings)
        }
        Some(cfg) => event(cfg),
    }
}

/// A timer trigger's schedule in words; an expression no words fit is shown as it is.
pub(crate) fn timer_label(trigger_id: &str, settings: &Value) -> String {
    if trigger_id == TIMER_CRON_TRIGGER {
        let expression = settings
            .get("cron")
            .and_then(Value::as_str)
            .map(str::trim)
            .unwrap_or_default();
        if expression.is_empty() {
            return tr("No schedule").to_string();
        }
        return cron_label(expression).unwrap_or_else(|| expression.to_string());
    }
    let minutes = interval_period_secs(settings).unwrap_or(3600) / 60;
    if minutes > 0 && minutes.is_multiple_of(60) {
        trf("Every {0} h", &[&(minutes / 60).to_string()])
    } else {
        trf("Every {0} min", &[&minutes.to_string()])
    }
}

/// The schedules people set most: every N minutes, every hour, a time every day, on weekdays or on
/// one day of the week.
fn cron_label(expression: &str) -> Option<String> {
    let fields: Vec<&str> = expression.split_whitespace().collect();
    let &[minute, hour, "*", "*", weekday] = fields.as_slice() else {
        return None;
    };
    if hour == "*" && weekday == "*" {
        if let Some(every) = minute.strip_prefix("*/") {
            let every: u32 = every.parse().ok()?;
            return Some(trf("Every {0} min", &[&every]));
        }
        return (minute == "0").then(|| tr("Every hour").to_string());
    }
    let (minute, hour): (u32, u32) = (minute.parse().ok()?, hour.parse().ok()?);
    if minute > 59 || hour > 23 {
        return None;
    }
    let time = format!("{hour:02}:{minute:02}");
    Some(match weekday {
        "*" => trf("Every day {0}", &[&time]),
        "1-5" => trf("Weekdays {0}", &[&time]),
        day => format!("{} {time}", weekday_label(day.parse().ok()?)?),
    })
}

/// The short name of a cron day of the week: 0 and 7 are Sunday.
pub(crate) fn weekday_label(day: u32) -> Option<&'static str> {
    Some(match day {
        0 | 7 => tr("Sun"),
        1 => tr("Mon"),
        2 => tr("Tue"),
        3 => tr("Wed"),
        4 => tr("Thu"),
        5 => tr("Fri"),
        6 => tr("Sat"),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use flux_flow::TIMER_INTERVAL_TRIGGER;
    use serde_json::json;

    fn cron(expression: &str) -> String {
        timer_label(TIMER_CRON_TRIGGER, &json!({ "cron": expression }))
    }

    #[test]
    fn common_schedules_read_as_words() {
        assert_eq!(cron("0 9 * * 1-5"), "Weekdays 09:00");
        assert_eq!(cron("5 18 * * *"), "Every day 18:05");
        assert_eq!(cron("0 18 * * 5"), "Fri 18:00");
        assert_eq!(cron("0 18 * * 7"), "Sun 18:00");
        assert_eq!(cron("0 * * * *"), "Every hour");
        assert_eq!(cron("*/30 * * * *"), "Every 30 min");
    }

    #[test]
    fn other_expressions_stay_as_they_are() {
        for expression in [
            "0 9 1 * *",
            "0 9,18 * * *",
            "15 * * * *",
            "0 99 * * *",
            "bad",
            "0 9 * * 8",
        ] {
            assert_eq!(cron(expression), expression);
        }
        assert_eq!(cron("  "), "No schedule");
    }

    #[test]
    fn intervals_are_in_hours_when_whole() {
        let every =
            |mins: u64| timer_label(TIMER_INTERVAL_TRIGGER, &json!({ "interval_mins": mins }));
        assert_eq!(every(120), "Every 2 h");
        assert_eq!(every(45), "Every 45 min");
    }
}
