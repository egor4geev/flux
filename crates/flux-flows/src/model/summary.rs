//! The run journal's lines in the user's language. The engine writes each run's summary in English
//! (`flow-runs.jsonl`, the logs); Pulse and the test run show them translated by the patterns the
//! engine writes them with (`flux_flow::engine`: `execute_from_inner`, `resolve_approval`, the
//! steps' `sanitized_summary`) — older journal entries included. A line no pattern knows is shown as
//! it is.

use std::time::{SystemTime, UNIX_EPOCH};

use flux_flow::{PauseReason, WorkKind};

use crate::model::flow_list::weekday_label;
use crate::service::pause_reason_label;
use flux_base::i18n::{month_label, tr, trf, trn};

/// `summary` of a run (a `RunLogEntry` or a test run's report) as the user reads it.
pub(crate) fn localized_run_summary(summary: &str) -> String {
    localize(summary.trim()).unwrap_or_else(|| summary.to_string())
}

/// [`pause_reason_label`] with the time the pause ends, when the reason knows it: «Тихие часы до
/// 10:00».
pub(crate) fn pause_reason_until(reason: &PauseReason) -> String {
    let label = pause_reason_label(reason);
    let ends = match reason {
        PauseReason::QuietHours { ends_at_unix } | PauseReason::CooldownActive { ends_at_unix } => {
            Some(*ends_at_unix)
        }
        PauseReason::QuotaExhausted { resets_at_unix } => *resets_at_unix,
        _ => None,
    };
    match ends {
        Some(at) => format!(
            "{label} {}",
            trf("until {0}", &[&clock_label(at, now_unix())])
        ),
        None => label,
    }
}

fn localize(summary: &str) -> Option<String> {
    if let Some(agent) = summary.strip_prefix("Agent \"").and_then(|s| {
        s.strip_suffix("\" is not available for private/hidden-chat automations yet.")
    }) {
        return Some(trf(
            "{0} isn't available for hidden chats yet — choose another agent.",
            &[&agent],
        ));
    }
    if let Some(label) = enclosed(summary, "Completed after approval (") {
        return Some(about(label, tr("after approval")));
    }
    if let Some(rest) = summary
        .strip_prefix("Completed ")
        .and_then(|rest| rest.strip_suffix(" steps)"))
    {
        let (label, steps) = rest.rsplit_once(" (")?;
        let steps: usize = steps.parse().ok()?;
        return Some(about(label, &trn(steps, "{n} step", "{n} steps")));
    }
    // A stopped run leads with why it stopped (the row is cut at its end), then the block.
    if let Some(rest) = summary.strip_prefix("Paused (") {
        let (reason, node) = rest.split_once(") on ")?;
        return Some(state_at(
            &pause_reason_until(&parse_pause_reason(reason)?),
            node,
        ));
    }
    if let Some(node) = summary.strip_prefix("Waiting for approval on ") {
        return Some(state_at(tr("waiting for approval"), node));
    }
    if let Some(label) = enclosed(summary, "Skipped by guard (") {
        return Some(about(label, tr("skipped by a condition")));
    }
    if let Some(label) = enclosed(summary, "Resolved approval (") {
        return Some(about(label, tr("decision made")));
    }
    if let Some(label) = enclosed(summary, "Action rejected (") {
        return Some(about(label, tr("action rejected")));
    }
    if let Some(label) = enclosed(summary, "Approved (") {
        return Some(about(label, tr("approved")));
    }
    if let Some(label) = enclosed(summary, "Rejected (") {
        return Some(about(label, tr("rejected")));
    }
    if let Some(rest) = summary
        .strip_prefix("Project check '")
        .and_then(|rest| rest.strip_suffix(')'))
    {
        let (node, code) = rest.rsplit_once("' failed (exit code ")?;
        return Some(about(
            node,
            &trf("project check failed with code {0}", &[&code]),
        ));
    }
    if let Some(rest) = summary.strip_prefix("Node '") {
        let (node, cause) = rest.rsplit_once("' failed (")?;
        let detail = match cause.strip_suffix(')')? {
            "agent error" => tr("agent error"),
            "state storage error" => tr("storage error"),
            "plugin tool error" => tr("plugin tool error"),
            "flux operation error" => tr("Flux operation error"),
            _ => return None,
        };
        return Some(about(node, detail));
    }
    if let Some(tool) = summary
        .strip_prefix("Plugin action '")
        .and_then(|rest| rest.strip_suffix("' failed (tool error)"))
    {
        return Some(trf("Plugin action “{0}” failed", &[&tool]));
    }
    if let Some(limit) = enclosed(summary, "Exceeded maximum step budget (") {
        return Some(trf("Step limit exceeded ({0})", &[&limit]));
    }
    if let Some(node) = summary
        .strip_prefix("Unknown node '")
        .and_then(|rest| rest.strip_suffix('\''))
    {
        return Some(trf("Unknown block “{0}”", &[&node]));
    }
    match summary {
        "Stopped by kill switch" | "Cancelled while kill switch was active" => {
            Some(tr("Stopped by “Stop All”").to_string())
        }
        "Flow was deleted before approval was resolved" => {
            Some(tr("The flow was deleted before the approval was decided").to_string())
        }
        _ => None,
    }
}

/// `subject · detail`, or the detail alone when the run had no subject (an event without a label).
fn about(subject: &str, detail: &str) -> String {
    let subject = subject.trim();
    if subject.is_empty() {
        capitalized(detail)
    } else {
        format!("{subject} · {detail}")
    }
}

/// `State · block` for a run that stopped at a block.
fn state_at(state: &str, node: &str) -> String {
    let node = node.trim();
    if node.is_empty() {
        capitalized(state)
    } else {
        format!("{} · {node}", capitalized(state))
    }
}

fn capitalized(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(chars).collect()
    })
}

/// The text between `prefix` and the closing `)` that ends `summary`.
fn enclosed<'a>(summary: &'a str, prefix: &str) -> Option<&'a str> {
    summary.strip_prefix(prefix)?.strip_suffix(')')
}

/// A [`PauseReason`] back from its `Debug` text — the form the engine's «Paused (…) on …» line
/// carries it in.
fn parse_pause_reason(text: &str) -> Option<PauseReason> {
    let text = text.trim();
    let (name, fields) = match text.split_once(" { ") {
        Some((name, rest)) => (name, rest.strip_suffix(" }")?),
        None => (text, ""),
    };
    let number = |key: &str| -> Option<u64> {
        let start = fields.find(&format!("{key}: "))? + key.len() + 2;
        let digits: String = fields[start..]
            .chars()
            .take_while(char::is_ascii_digit)
            .collect();
        digits.parse().ok()
    };
    let optional_number = |key: &str| -> Option<Option<u64>> {
        let start = fields.find(&format!("{key}: "))? + key.len() + 2;
        let value = &fields[start..];
        if value.starts_with("None") {
            return Some(None);
        }
        Some(Some(number_in(value.strip_prefix("Some(")?)?))
    };
    Some(match name {
        "QuotaExhausted" => PauseReason::QuotaExhausted {
            resets_at_unix: optional_number("resets_at_unix")?,
        },
        "RegionBlocked" => {
            let value = fields.strip_prefix("country: ")?;
            let country = if value == "None" {
                None
            } else {
                Some(
                    value
                        .strip_prefix("Some(\"")?
                        .strip_suffix("\")")?
                        .to_string(),
                )
            };
            PauseReason::RegionBlocked { country }
        }
        "RegionChecking" => PauseReason::RegionChecking,
        "NoReadyAgent" => PauseReason::NoReadyAgent,
        "OnBattery" => PauseReason::OnBattery,
        "ThermalThrottling" => PauseReason::ThermalThrottling,
        "LowDiskSpace" => PauseReason::LowDiskSpace {
            available_bytes: number("available_bytes")?,
            required_bytes: number("required_bytes")?,
        },
        "ConcurrencyLimit" => PauseReason::ConcurrencyLimit {
            work_kind: match fields.strip_prefix("work_kind: ")? {
                "Chat" => WorkKind::Chat,
                "Code" => WorkKind::Code,
                _ => return None,
            },
        },
        "ContextBusy" => PauseReason::ContextBusy,
        "CooldownActive" => PauseReason::CooldownActive {
            ends_at_unix: number("ends_at_unix")?,
        },
        "QuietHours" => PauseReason::QuietHours {
            ends_at_unix: number("ends_at_unix")?,
        },
        _ => return None,
    })
}

fn number_in(text: &str) -> Option<u64> {
    let digits: String = text.chars().take_while(char::is_ascii_digit).collect();
    digits.parse().ok()
}

/// Local clock time of `at` as seen on `now`'s day: «10:00», «10:00 завтра», «12 декабря 10:00».
fn clock_label(at: u64, now: u64) -> String {
    let (at_day, (_, month, day, hour, minute, _)) = local_day(at);
    let (now_day, _) = local_day(now);
    let time = format!("{hour:02}:{minute:02}");
    match at_day - now_day {
        0 => time,
        1 => trf("{0} tomorrow", &[&time]),
        _ => trf("{0} {1}, {2}", &[&month_label(month), &day, &time]),
    }
}

/// When something in the past happened, by the local clock: «today, 09:00», «yesterday, 18:20»,
/// «Fri, 18:00» within a week, «12 декабря, 10:00» before that.
pub(crate) fn past_time_label(at: u64, now: u64) -> String {
    let (at_day, (_, month, day, hour, minute, _)) = local_day(at);
    let (now_day, _) = local_day(now);
    let time = format!("{hour:02}:{minute:02}");
    match now_day - at_day {
        0 => trf("today, {0}", &[&time]),
        1 => trf("yesterday, {0}", &[&time]),
        // The first day of the epoch was a Thursday.
        2..=6 => match weekday_label((at_day + 4).rem_euclid(7) as u32) {
            Some(weekday) => format!("{weekday}, {time}"),
            None => time,
        },
        _ => trf("{0} {1}, {2}", &[&month_label(month), &day, &time]),
    }
}

/// The local calendar day number of `unix` and its civil date and time.
fn local_day(unix: u64) -> (i64, (i64, u32, u32, u32, u32, u32)) {
    let seconds = i64::try_from(unix).unwrap_or(i64::MAX);
    let local = seconds.saturating_add(i64::from(flux_platform::time::local_utc_offset(seconds)));
    (local.div_euclid(86_400), flux_platform::time::civil(local))
}

pub(crate) fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn every_reason() -> Vec<PauseReason> {
        vec![
            PauseReason::QuotaExhausted {
                resets_at_unix: Some(1_796_806_800),
            },
            PauseReason::QuotaExhausted {
                resets_at_unix: None,
            },
            PauseReason::RegionBlocked {
                country: Some("RU".into()),
            },
            PauseReason::RegionBlocked { country: None },
            PauseReason::RegionChecking,
            PauseReason::NoReadyAgent,
            PauseReason::OnBattery,
            PauseReason::ThermalThrottling,
            PauseReason::LowDiskSpace {
                available_bytes: 10,
                required_bytes: 20,
            },
            PauseReason::ConcurrencyLimit {
                work_kind: WorkKind::Chat,
            },
            PauseReason::ConcurrencyLimit {
                work_kind: WorkKind::Code,
            },
            PauseReason::ContextBusy,
            PauseReason::CooldownActive {
                ends_at_unix: 1_796_880_000,
            },
            PauseReason::QuietHours {
                ends_at_unix: 1_796_882_400,
            },
        ]
    }

    #[test]
    fn past_times_name_the_day_the_shorter_the_closer() {
        // Noon of a local day, so the days around it are the same in every time zone.
        let offset = i64::from(flux_platform::time::local_utc_offset(1_796_806_800));
        let noon = (((1_796_806_800 + offset) / 86_400) * 86_400 + 43_200 - offset) as u64;
        let day = 86_400;
        assert_eq!(past_time_label(noon, noon), "today, 12:00");
        assert_eq!(past_time_label(noon - day, noon), "yesterday, 12:00");
        let week = past_time_label(noon - 3 * day, noon);
        assert!(
            week.ends_with(", 12:00") && week.len() == "Fri, 12:00".len(),
            "{week}"
        );
        assert!(past_time_label(noon - 30 * day, noon).len() > week.len());
    }

    #[test]
    fn every_pause_reason_comes_back_from_its_debug_text() {
        for reason in every_reason() {
            assert_eq!(
                parse_pause_reason(&format!("{reason:?}")),
                Some(reason.clone()),
                "{reason:?}"
            );
        }
        assert_eq!(parse_pause_reason("SomethingNew"), None);
    }

    #[test]
    fn engine_summaries_become_readable_lines() {
        // The engine's own format strings (`engine.rs`), the author's journal lines among them.
        for reason in every_reason() {
            let line = localized_run_summary(&format!("Paused ({reason:?}) on Guard: quiet"));
            assert!(line.ends_with(" · Guard: quiet"), "{line}");
            assert!(!line.contains('{') && !line.contains("Paused ("), "{line}");
        }
        assert_eq!(
            localized_run_summary("Completed Любимая Жена ❤️🎁 (8 steps)"),
            "Любимая Жена ❤️🎁 · 8 steps"
        );
        assert_eq!(
            localized_run_summary("Completed Team (1) chat (1 steps)"),
            "Team (1) chat · 1 step"
        );
        assert_eq!(localized_run_summary("Completed  (3 steps)"), "3 steps");
        assert_eq!(
            localized_run_summary("Action rejected (Alexey Popov)"),
            "Alexey Popov · action rejected"
        );
        assert_eq!(
            localized_run_summary("Completed after approval (Team)"),
            "Team · after approval"
        );
        assert_eq!(
            localized_run_summary("Waiting for approval on Approve"),
            "Waiting for approval · Approve"
        );
        assert!(
            localized_run_summary("Paused (QuietHours { ends_at_unix: 1796882400 }) on Guard")
                .starts_with("Quiet hours until ")
        );
        assert_eq!(
            localized_run_summary("Node 'Find task' failed (agent error)"),
            "Find task · agent error"
        );
        assert_eq!(
            localized_run_summary("Project check 'Unit tests' failed (exit code 2)"),
            "Unit tests · project check failed with code 2"
        );
        assert_eq!(
            localized_run_summary("Plugin action 'send_message' failed (tool error)"),
            "Plugin action “send_message” failed"
        );
        assert_eq!(
            localized_run_summary("Stopped by kill switch"),
            "Stopped by “Stop All”"
        );
        // Unknown lines stay as they are.
        assert_eq!(localized_run_summary("Something else"), "Something else");
        assert_eq!(
            localized_run_summary("Node 'X' failed (new cause)"),
            "Node 'X' failed (new cause)"
        );
    }

    #[test]
    fn pause_end_names_the_day_only_when_it_is_not_today() {
        // Local noon of a fixed day, so an hour later is still the same day.
        let base: u64 = 1_796_882_400;
        let offset = i64::from(flux_platform::time::local_utc_offset(base as i64));
        let local = base as i64 + offset;
        let noon = (local - local.rem_euclid(86_400) + 12 * 3600 - offset) as u64;
        assert_eq!(clock_label(noon + 3600, noon), "13:00");
        assert_eq!(clock_label(noon + 86_400, noon), "12:00 tomorrow");
        let far = clock_label(noon + 3 * 86_400, noon);
        assert!(
            far.ends_with(", 12:00") && far.len() > ", 12:00".len(),
            "{far}"
        );
    }
}
