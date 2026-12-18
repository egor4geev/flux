use gpui::{App, KeyBinding, actions};

actions!(
    claude,
    [
        /// ⌘Esc: shows the console and focuses it; from the console, back to the last chat (else the
        /// editor).
        ToggleClaude,
        /// ⌥⌘K: the editor's file and selected lines go into the message as a mention.
        AddSelectionToClaude,
        /// A new session in a new editor tab.
        NewSession,
        /// Stops the running turn of the current session (Esc in the message field).
        Interrupt,
        /// The current session goes on in the terminal CLI (`claude --resume`): for what only the
        /// terminal does (`/config`, `/mcp`).
        OpenInTerminal,
        /// Renames the current session.
        RenameSession,
        /// Closes the current session's tab (the session stays in the console).
        CloseSession,
        /// Signs in to Claude: `claude auth login` in a terminal.
        SignIn,
        /// Looks for `claude` and the sign-in again (after installing or signing in).
        CheckAgain,
        /// Settings → Claude Code.
        OpenSettings,
        /// "Resume Session…" (the history button, `/resume`, the palette): the project's saved
        /// sessions in a popup; the chosen one comes back in a tab (part 9.2).
        ResumeSession,
    ]
);

/// The official installer and Homebrew, as the Claude Code documentation gives them.
#[cfg(not(windows))]
pub const INSTALL_COMMANDS: [(&str, &str); 2] = [
    (
        "Native installer",
        "curl -fsSL https://claude.ai/install.sh | bash",
    ),
    ("Homebrew", "brew install --cask claude-code"),
];

/// Windows: the official installer (a PowerShell command: the terminal's shell there) and npm, as
/// the Claude Code documentation gives them.
#[cfg(windows)]
pub const INSTALL_COMMANDS: [(&str, &str); 2] = [
    (
        "Native installer",
        "irm https://claude.ai/install.ps1 | iex",
    ),
    ("npm", "npm install -g @anthropic-ai/claude-code"),
];

pub fn init(cx: &mut App) {
    crate::agents::system_notify::init(cx);
    crate::base::keymap::bind_keys(
        cx,
        [
            KeyBinding::new("cmd-shift-1", ToggleClaude, Some("Workspace")),
            // macOS sends cmd-shift-1 as cmd-!: shift is already accounted for in the character.
            KeyBinding::new("cmd-!", ToggleClaude, Some("Workspace")),
            KeyBinding::new("cmd-escape", ToggleClaude, Some("Workspace")),
            KeyBinding::new("alt-cmd-k", AddSelectionToClaude, Some("Editor")),
        ],
    );
}

/// Whether at least one coding agent is on (Settings → Agents): off hides the launchpad icon and
/// keys.
pub fn enabled(cx: &App) -> bool {
    crate::base::agent_registry::has_enabled_agent(cx)
}
