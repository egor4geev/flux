//! Claude-specific mode/effort wire enums and JSON parsers, backed by [`flux_agent`] value types.

use std::time::{Duration, UNIX_EPOCH};

use serde_json::Value;

pub use flux_agent::types::{
    BackgroundTask, ContextUsage, EffortOption, ImageAttachment, LimitStatus, LimitWindow,
    ModeOption, ModeRole, ModelOption, Priority, RateLimits, SlashCommand, UserInput, parse_time,
};

/// How Claude asks before acting (`--permission-mode`, `set_permission_mode`; ⇧⇥ in the CLI).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash)]
pub enum PermissionMode {
    #[default]
    Default,
    AcceptEdits,
    Plan,
    DontAsk,
    Auto,
    BypassPermissions,
}

impl PermissionMode {
    pub const ALL: [PermissionMode; 6] = [
        PermissionMode::Default,
        PermissionMode::AcceptEdits,
        PermissionMode::Plan,
        PermissionMode::DontAsk,
        PermissionMode::Auto,
        PermissionMode::BypassPermissions,
    ];

    pub fn wire(self) -> &'static str {
        match self {
            PermissionMode::Default => "default",
            PermissionMode::AcceptEdits => "acceptEdits",
            PermissionMode::Plan => "plan",
            PermissionMode::DontAsk => "dontAsk",
            PermissionMode::Auto => "auto",
            PermissionMode::BypassPermissions => "bypassPermissions",
        }
    }

    pub fn from_wire(name: &str) -> Option<Self> {
        Some(match name {
            "default" | "manual" => PermissionMode::Default,
            "acceptEdits" => PermissionMode::AcceptEdits,
            "plan" => PermissionMode::Plan,
            "dontAsk" => PermissionMode::DontAsk,
            "auto" => PermissionMode::Auto,
            "bypassPermissions" => PermissionMode::BypassPermissions,
            _ => return None,
        })
    }

    pub fn role(self) -> ModeRole {
        match self {
            PermissionMode::Default => ModeRole::Default,
            PermissionMode::AcceptEdits => ModeRole::AcceptEdits,
            PermissionMode::Plan => ModeRole::Plan,
            PermissionMode::DontAsk => ModeRole::DontAsk,
            PermissionMode::Auto => ModeRole::Auto,
            PermissionMode::BypassPermissions => ModeRole::BypassPermissions,
        }
    }

    pub fn to_option(self) -> ModeOption {
        let (name, description) = match self {
            PermissionMode::Default => ("Ask before edits", "Ask before edits and commands"),
            PermissionMode::AcceptEdits => (
                "Accept edits",
                "Approve edits in the project without asking",
            ),
            PermissionMode::Plan => ("Plan mode", "Explore and present a plan before editing"),
            PermissionMode::DontAsk => ("Allowed only", "Deny anything not allowed in advance"),
            PermissionMode::Auto => (
                "Auto mode",
                "Classifier approves safe actions automatically",
            ),
            PermissionMode::BypassPermissions => {
                ("Bypass permissions", "Skip all permission checks")
            }
        };
        ModeOption {
            id: self.wire().to_string(),
            name: name.to_string(),
            description: description.to_string(),
            role: self.role(),
        }
    }
}

/// All Claude permission modes as [`ModeOption`]s.
pub fn claude_modes() -> Vec<ModeOption> {
    PermissionMode::ALL
        .into_iter()
        .map(PermissionMode::to_option)
        .collect()
}

/// How hard the model thinks (`--effort`; not every model supports every level).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Effort {
    Low,
    Medium,
    High,
    XHigh,
    Max,
}

impl Effort {
    pub const ALL: [Effort; 5] = [
        Effort::Low,
        Effort::Medium,
        Effort::High,
        Effort::XHigh,
        Effort::Max,
    ];

    pub fn wire(self) -> &'static str {
        match self {
            Effort::Low => "low",
            Effort::Medium => "medium",
            Effort::High => "high",
            Effort::XHigh => "xhigh",
            Effort::Max => "max",
        }
    }

    pub fn from_wire(name: &str) -> Option<Self> {
        Effort::ALL.into_iter().find(|effort| effort.wire() == name)
    }

    pub fn to_option(self) -> EffortOption {
        let name = match self {
            Effort::Low => "Low",
            Effort::Medium => "Medium",
            Effort::High => "High",
            Effort::XHigh => "Extra high",
            Effort::Max => "Max",
        };
        EffortOption {
            id: self.wire().to_string(),
            name: name.to_string(),
        }
    }
}

/// All Claude effort levels as [`EffortOption`]s.
pub fn claude_efforts() -> Vec<EffortOption> {
    Effort::ALL.into_iter().map(Effort::to_option).collect()
}

pub fn model_from_json(value: &Value) -> Option<ModelOption> {
    Some(ModelOption {
        id: value["value"].as_str()?.to_string(),
        display_name: value["displayName"]
            .as_str()
            .or_else(|| value["value"].as_str())?
            .to_string(),
        description: value["description"].as_str().unwrap_or("").to_string(),
        resolved: value["resolvedModel"]
            .as_str()
            .filter(|id| !id.is_empty())
            .map(str::to_string),
        efforts: value["supportedEffortLevels"]
            .as_array()
            .map(|levels| {
                levels
                    .iter()
                    .filter_map(|level| Some(Effort::from_wire(level.as_str()?)?.to_option()))
                    .collect()
            })
            .unwrap_or_default(),
        disabled: value["disabled"].as_bool().unwrap_or(false),
        supports_auto_mode: value["supportsAutoMode"].as_bool().unwrap_or(false),
    })
}

pub fn command_from_json(value: &Value) -> Option<SlashCommand> {
    Some(SlashCommand {
        name: value["name"].as_str()?.to_string(),
        description: value["description"].as_str().unwrap_or("").to_string(),
        argument_hint: value["argumentHint"]
            .as_str()
            .filter(|hint| !hint.is_empty())
            .map(str::to_string),
        aliases: value["aliases"]
            .as_array()
            .map(|aliases| {
                aliases
                    .iter()
                    .filter_map(|alias| Some(alias.as_str()?.to_string()))
                    .collect()
            })
            .unwrap_or_default(),
        builtin: value["builtin"].as_bool().unwrap_or(false),
    })
}

/// Parses `rate_limit_event.rate_limit_info` (fractions and epoch seconds).
pub fn rate_limits_from_event(info: &Value) -> RateLimits {
    let window = |name: &str| {
        let window = &info["unifiedWindows"][name];
        Some(LimitWindow {
            utilization: window["utilization"].as_f64()? as f32,
            resets_at: UNIX_EPOCH + Duration::from_secs(window["resetsAt"].as_u64()?),
        })
    };
    RateLimits {
        status: match info["status"].as_str() {
            Some("allowed_warning") => LimitStatus::Warning,
            Some("rejected") => LimitStatus::Rejected,
            _ => LimitStatus::Allowed,
        },
        five_hour: window("five_hour"),
        seven_day: window("seven_day"),
        groups: Vec::new(),
    }
}

/// Parses the answer of `get_usage` (percents 0–100 and ISO 8601 reset times).
pub fn rate_limits_from_usage(response: &Value) -> Option<RateLimits> {
    let limits = response
        .get("rate_limits")
        .filter(|limits| !limits.is_null())?;
    let window = |name: &str| {
        let window = &limits[name];
        Some(LimitWindow {
            utilization: (window["utilization"].as_f64()? / 100.) as f32,
            resets_at: parse_time(window["resets_at"].as_str()?)?,
        })
    };
    let (five_hour, seven_day) = (window("five_hour"), window("seven_day"));
    if five_hour.is_none() && seven_day.is_none() {
        return None;
    }
    let full = [&five_hour, &seven_day]
        .iter()
        .any(|window| window.is_some_and(|window| window.utilization >= 1.));
    Some(RateLimits {
        status: if full {
            LimitStatus::Rejected
        } else {
            LimitStatus::Allowed
        },
        five_hour,
        seven_day,
        groups: Vec::new(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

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
        assert!(parse_time("yesterday").is_none());
    }

    #[test]
    fn usage_limits_come_in_percents() {
        let response = json!({ "rate_limits": {
            "five_hour": { "utilization": 12, "resets_at": "2026-10-10T01:10:00Z" },
            "seven_day": { "utilization": 49.5, "resets_at": "2026-10-14T00:00:00Z" },
        }});
        let limits = rate_limits_from_usage(&response).unwrap();
        assert!((limits.five_hour.unwrap().utilization - 0.12).abs() < 1e-6);
        assert!((limits.seven_day.unwrap().utilization - 0.495).abs() < 1e-6);
        assert_eq!(limits.status, LimitStatus::Allowed);
        assert!(rate_limits_from_usage(&json!({ "rate_limits": null })).is_none());
    }
}
