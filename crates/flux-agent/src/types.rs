//! Shared value types: agent identity, descriptors, capabilities, models, modes, thinking levels,
//! rate limits, context usage, slash commands, and user input.

use std::borrow::Borrow;
use std::fmt;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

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

/// Visual icon kind for an agent (mapped to SVG masks and brand styles in the UI).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum AgentIcon {
    Claude,
    Gemini,
    ChatGpt,
    /// A custom or future agent icon identified by name.
    Custom(String),
}

/// An install command offered in Welcome / Settings when an agent CLI is missing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstallOption {
    /// Short label: `"Native installer"`, `"Homebrew"`, `"npm"`.
    pub label: String,
    /// Shell command typed into Flux's terminal (never executed without user confirmation).
    pub command: String,
}

/// Static description of an agent registered in [`crate::AgentRegistry`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AgentDescriptor {
    pub id: AgentId,
    /// Short name used on buttons and chips: `"Claude"`, `"Gemini"`.
    pub name: String,
    /// Full name used in Welcome and Settings: `"Claude Code"`, `"Google Gemini"`.
    pub full_name: String,
    /// CLI label shown under the full name in Settings: `"Claude Code CLI"`, `"Antigravity CLI"`.
    pub cli_label: String,
    pub icon: AgentIcon,
    /// Primary brand color (RGB hex, e.g. `0xD97757` for Claude, `0x4E8CF7` for Gemini).
    pub brand_color: u32,
    /// Executable basenames to stop in Flux terminals when the country check blocks this agent.
    pub process_names: Vec<String>,
    /// Countries blocked by default for this agent (ISO 3166-1 alpha-2, upper case).
    pub default_blocked_countries: Vec<String>,
    /// Platform-appropriate commands to install this agent's CLI.
    pub install_commands: Vec<InstallOption>,
    pub docs_url: Option<String>,
}

/// What an agent supports. Windows, cards, settings, and plugins adapt to these flags instead of
/// checking agent IDs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Capabilities {
    /// Subscription quota windows (5h / weekly).
    pub rate_limits: bool,
    /// Context window usage (`used` / `max` tokens).
    pub context_usage: bool,
    /// User can edit a proposed file diff before accepting it (Claude `updatedInput`).
    pub edit_diff_before_accept: bool,
    /// User can edit an earlier message and branch/resend from that point.
    pub edit_and_resend: bool,
    /// File rollback (per-edit, per-turn, or to a message) and Commit panel changelist.
    pub file_rollback: bool,
    /// Live streaming of nested subagent steps inside the parent call.
    pub live_subagents: bool,
    /// `!` shell output can be handed to the agent as context without starting a turn.
    pub shell_context_without_turn: bool,
    /// Post-edit hook that feeds new LSP diagnostics directly back after an edit.
    pub post_edit_diagnostics_hook: bool,
    /// Interactive multiple-choice / free-form questions (`AskUserQuestion`, ACP `elicitation`).
    pub questions: bool,
    /// Blocking plan-approval card (`ExitPlanMode`).
    pub plan_approval: bool,
    /// Live task checklist (`TaskCreate`/`TodoWrite`, `update_steps`, ACP `plan`).
    pub tasks: bool,
    /// Background shell / subagent tasks reported asynchronously.
    pub background_tasks: bool,
    /// Image attachments in user messages.
    pub images: bool,
    /// Listing and loading saved sessions for a project.
    pub history: bool,
    /// Deleting saved sessions.
    pub delete_session: bool,
    /// Renaming a session in the agent's own storage.
    pub rename_session: bool,
    /// Opening a session in Flux's integrated terminal.
    pub open_in_terminal: bool,
    /// One-shot prompt without leaving a session in history (e.g. commit message generation).
    pub one_shot_ask: bool,
    /// Flux and plugin tools exposed over MCP.
    pub mcp_tools: bool,
    /// Sending a follow-up / steering message while a turn is running.
    pub mid_turn_steer: bool,
}

/// Semantic role of a permission/execution mode. UI actions and plugins ("Plan with {agent}",
/// "Accept edits") look up a mode by role instead of hardcoding agent-specific mode IDs.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, Default, serde::Serialize, serde::Deserialize,
)]
pub enum ModeRole {
    /// Ask before edits and commands.
    #[default]
    Default,
    /// Approve file edits in the workspace without asking.
    AcceptEdits,
    /// Read-only planning before executing changes.
    Plan,
    /// Automated classifier / safe approvals.
    Auto,
    /// Deny anything that would ask.
    DontAsk,
    /// Skip all permission checks.
    BypassPermissions,
    /// Agent-specific mode that doesn't map to a standard role.
    Custom,
}

/// A mode offered by an agent.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ModeOption {
    /// Wire identifier sent back to the agent (`"acceptEdits"`, `"accept-edits"`, `"plan"`, …).
    pub id: String,
    pub name: String,
    pub description: String,
    pub role: ModeRole,
}

/// Finds the first mode matching `role`.
pub fn find_mode_by_role(modes: &[ModeOption], role: ModeRole) -> Option<&ModeOption> {
    modes.iter().find(|mode| mode.role == role)
}

/// A thinking / reasoning effort level offered by an agent or model.
#[derive(Debug, Clone, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct EffortOption {
    /// Wire identifier (`"low"`, `"medium"`, `"high"`, `"xhigh"`, `"max"`).
    pub id: String,
    /// Display name (`"Low"`, `"Extra"`, `"Max"`).
    pub name: String,
}

/// A model offered by an agent.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ModelOption {
    /// Wire identifier (`"opus"`, `"gemini-4-neon"`, …).
    pub id: String,
    pub display_name: String,
    pub description: String,
    /// Concrete resolved model ID when `id` is an alias (e.g. `"default"` -> `"claude-opus-5-5"`).
    pub resolved: Option<String>,
    /// Supported effort levels; empty means the model has no separate effort selector.
    pub efforts: Vec<EffortOption>,
    /// Listed by the agent but currently unavailable.
    pub disabled: bool,
    pub supports_auto_mode: bool,
}

/// A slash command or skill advertised by the agent.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SlashCommand {
    /// Command name without leading `/` (e.g. `"compact"`, `"plan"`).
    pub name: String,
    pub description: String,
    pub argument_hint: Option<String>,
    pub aliases: Vec<String>,
    pub builtin: bool,
}

/// What a new session offers before its process starts: the models, slash commands and default
/// model a draft's pickers and `/` menu show ([`crate::AgentFactory::session_catalog`]).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SessionCatalog {
    pub models: Vec<ModelOption>,
    pub commands: Vec<SlashCommand>,
    /// The agent's own default model (e.g. `currentModelId` from `session/new`), used by drafts
    /// when Settings → Agents leaves the model on default.
    pub default_model: Option<String>,
}

/// Subscription rate limits for an agent.
///
/// Primary windows (`five_hour` and `seven_day`) represent the active/default quota group for
/// compact status-bar and console display. Agents with multiple quota groups (such as Gemini's
/// `"Gemini Models"` and `"Claude and GPT models"`) also populate `groups`.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct RateLimits {
    pub status: LimitStatus,
    pub five_hour: Option<LimitWindow>,
    pub seven_day: Option<LimitWindow>,
    pub groups: Vec<LimitGroup>,
}

/// One quota group when an agent tracks separate pools for different model families.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct LimitGroup {
    pub name: String,
    pub description: Option<String>,
    pub five_hour: Option<LimitWindow>,
    pub seven_day: Option<LimitWindow>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum LimitStatus {
    #[default]
    Allowed,
    /// Close to a limit.
    Warning,
    /// A limit is reached: requests fail until it resets.
    Rejected,
}

#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct LimitWindow {
    /// Used fraction in `0.0..=1.0` (`1.0 - remaining_fraction` for APIs reporting remaining quota).
    pub utilization: f32,
    pub resets_at: SystemTime,
}

/// Context window utilization.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ContextUsage {
    pub used: u64,
    pub max: u64,
}

impl ContextUsage {
    /// Fill fraction in `0.0..=1.0`.
    pub fn fraction(&self) -> f32 {
        if self.max == 0 {
            0.0
        } else {
            (self.used as f32 / self.max as f32).clamp(0.0, 1.0)
        }
    }
}

/// A background command or subagent tracked by the agent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackgroundTask {
    pub task_id: String,
    /// `"local_bash"`, `"local_agent"`, …
    pub task_type: String,
    pub description: String,
}

/// What the user sends in a message.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct UserInput {
    pub text: String,
    pub images: Vec<ImageAttachment>,
    /// While a turn is running: `None` queues/steers according to the agent; `Now` interrupts.
    pub priority: Option<Priority>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImageAttachment {
    /// `"image/png"`, `"image/jpeg"`, `"image/gif"`, `"image/webp"`.
    pub media_type: String,
    /// The encoded bytes: in memory (what the user attaches), or a transcript's picture in the
    /// cache on disk (`picture_store`).
    pub data: crate::picture_store::ImageBytes,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Priority {
    Now,
    Next,
    Later,
}

impl Priority {
    pub fn wire(self) -> &'static str {
        match self {
            Priority::Now => "now",
            Priority::Next => "next",
            Priority::Later => "later",
        }
    }
}

/// Lifecycle state of a user message sent while a turn is running.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MessageLifecycle {
    Queued,
    Started,
    Completed,
    Cancelled,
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
