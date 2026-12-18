use std::path::PathBuf;

/// Claude Code (stage 9): the chat's defaults, edited in Settings → Claude Code. A new session
/// starts with them; the chat's own pickers change only that session.
#[derive(Debug, Clone, PartialEq)]
pub struct ClaudeSettings {
    /// Claude Code is on: the launchpad icon, ⌘Esc, the commands.
    pub enabled: bool,
    /// The `claude` executable the user chose; `None` — found on the PATH and in the usual places.
    pub path: Option<PathBuf>,
    /// The model of new sessions: an alias ("opus", "sonnet") or a full name; `None` — the CLI's
    /// default.
    pub model: Option<String>,
    /// The effort of new sessions ("low" … "max"); `None` — the CLI's default.
    pub effort: Option<String>,
    /// The permission mode of new sessions ("default", "acceptEdits", "plan"…); `None` — the CLI's
    /// default.
    pub permission_mode: Option<String>,
    /// An edit Claude asks about opens in a diff tab as well, not only as a card in the chat.
    pub diff_tabs: bool,
    /// The editor's selection goes along with a message (a chip above the field).
    pub share_selection: bool,
    /// The subscription's limits (5 hours, 7 days) in the status bar.
    pub show_limits: bool,
    /// More arguments for `claude`, as the user typed them.
    pub extra_args: Vec<String>,
    /// The sessions open when the project closed come back when it opens (part 9.2).
    pub restore_sessions: bool,
    /// Claude gets Flux's tools: problems of the language servers, navigation, the open files
    /// (the `flux` MCP server, part 9.2).
    pub flux_tools: bool,
    /// After an edit of Claude, the problems language servers find in the file go back to Claude.
    pub report_problems: bool,
    /// After a `!` command, Claude answers its output at once (a turn starts); off — the output
    /// only goes to Claude as context for the next message (part 10.2); ⌘↵ runs a command the
    /// other way. Saved as `answer_commands`: the earlier `respond_to_commands` was off by default
    /// and every saved file kept that `false`, so a new key lets the new default (on) take hold.
    pub answer_commands: bool,
    /// A macOS notification when a session finishes or waits for an answer while Flux isn't the
    /// active app (part 10.2).
    pub system_notifications: bool,
    /// The country check (part «Флаг страны», [`crate::base::region_guard`]): Claude is blocked while
    /// the IP address is in one of `blocked_countries` or its country can't be told.
    pub country_check: bool,
    /// ISO 3166-1 alpha-2 codes, upper case; Russia by default.
    pub blocked_countries: Vec<String>,
    /// Outbound proxy routing for Claude's processes and country check.
    pub proxy: flux_agent::ProxyConfig,
}
