//! Shared value types: agent identity, descriptors, capabilities, models, modes, thinking levels,
//! rate limits, context usage, slash commands, and user input.

use std::borrow::Borrow;
use std::fmt;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub use crate::api::{
    AgentDescriptor, AgentIcon, BackgroundTask, Capabilities, ContextUsage, EffortOption,
    ImageAttachment, InstallOption, LimitGroup, LimitStatus, LimitWindow, MessageLifecycle,
    ModeOption, ModeRole, ModelOption, Priority, RateLimits, SessionCatalog, SlashCommand,
    UserInput,
};

/// Stable identifier of an agent factory: `"claude"`, `"gemini"`, …
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub struct AgentId(String);

impl AgentId {
    pub fn new(id: impl Into<String>) -> Self {
        AgentId(id.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for AgentId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl From<&str> for AgentId {
    fn from(value: &str) -> Self {
        AgentId(value.to_string())
    }
}

impl From<String> for AgentId {
    fn from(value: String) -> Self {
        AgentId(value)
    }
}

impl Borrow<str> for AgentId {
    fn borrow(&self) -> &str {
        &self.0
    }
}

impl AsRef<str> for AgentId {
    fn as_ref(&self) -> &str {
        &self.0
    }
}

/// Finds the first mode matching `role`.
pub fn find_mode_by_role(modes: &[ModeOption], role: ModeRole) -> Option<&ModeOption> {
    modes.iter().find(|mode| mode.role == role)
}

/// Parses an ISO 8601 / RFC 3339 timestamp (`"2026-11-30T15:10:37Z"`,
/// `"2026-10-10T04:10:00.5+03:00"`).
pub fn parse_time(text: &str) -> Option<SystemTime> {
    let (date, rest) = text.split_once('T')?;
    let mut date = date.split('-').map(|part| part.parse::<i64>().ok());
    let (year, month, day) = (date.next()??, date.next()??, date.next()??);
    let time_end = rest.find(['Z', 'z', '+', '-']).unwrap_or(rest.len());
    let (time, zone) = rest.split_at(time_end);
    let mut clock = time.split(':');
    let hour: i64 = clock.next()?.parse().ok()?;
    let minute: i64 = clock.next()?.parse().ok()?;
    let second: f64 = clock.next().unwrap_or("0").parse().ok()?;
    let offset = match zone.chars().next() {
        None | Some('Z') | Some('z') => 0,
        Some(sign) => {
            let (hours, minutes) = zone[1..].split_once(':').unwrap_or((&zone[1..], "0"));
            let minutes = hours.parse::<i64>().ok()? * 60 + minutes.parse::<i64>().ok()?;
            if sign == '-' {
                -minutes * 60
            } else {
                minutes * 60
            }
        }
    };
    // Civil date to days since 1970-01-01 (Howard Hinnant's algorithm).
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let year_of_era = year - era * 400;
    let day_of_year = (153 * (month + if month > 2 { -3 } else { 9 }) + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    let days = era * 146_097 + day_of_era - 719_468;
    let seconds = days * 86_400 + hour * 3_600 + minute * 60 - offset;
    let time = seconds as f64 + second;
    (time >= 0.0).then(|| UNIX_EPOCH + Duration::from_secs_f64(time))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_parse_with_zones_and_fractions() {
        let at = |text| {
            parse_time(text)
                .unwrap()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_secs()
        };
        assert_eq!(at("1970-01-01T00:00:00Z"), 0);
        assert_eq!(at("2026-10-10T01:10:00Z"), 1_791_594_600);
        assert_eq!(at("2026-10-10T04:10:00.5+03:00"), 1_791_594_600);
        assert_eq!(at("2026-10-09T20:10:00-05:00"), 1_791_594_600);
        assert!(parse_time("not-a-date").is_none());
    }

    #[test]
    fn mode_lookup_by_role_works() {
        let modes = vec![
            ModeOption {
                id: "default".into(),
                name: "Default".into(),
                description: String::new(),
                role: ModeRole::Default,
            },
            ModeOption {
                id: "accept-edits".into(),
                name: "Accept edits".into(),
                description: String::new(),
                role: ModeRole::AcceptEdits,
            },
            ModeOption {
                id: "plan".into(),
                name: "Plan".into(),
                description: String::new(),
                role: ModeRole::Plan,
            },
        ];
        assert_eq!(
            find_mode_by_role(&modes, ModeRole::AcceptEdits).map(|m| m.id.as_str()),
            Some("accept-edits")
        );
        assert_eq!(
            find_mode_by_role(&modes, ModeRole::Plan).map(|m| m.id.as_str()),
            Some("plan")
        );
        assert!(find_mode_by_role(&modes, ModeRole::BypassPermissions).is_none());
    }
}
