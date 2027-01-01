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
    /// It has no tools of its own to read and search files: it does that with shell commands, which
    /// its sandbox lets run unasked.
    pub reads_with_shell: bool,
}
