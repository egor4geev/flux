use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use futures::channel::mpsc::UnboundedReceiver;

use crate::{
    AgentConnection, AgentDescriptor, AgentError, AgentEvent, AgentSettings, AgentStatus,
    Capabilities, EffortOption, ModeOption, RateLimits, RouteKey, SavedSession, Session,
    SessionCatalog, SessionStartOptions, SettingField, TerminalCommand,
};

/// Factory for one agent integration (e.g. Claude Code, Google Gemini via `agy acp`).
///
/// Blocking methods (`probe`, `list_sessions`, `load_session`, `delete_session`, `ask`,
/// `fetch_limits`, `message_parent`) are called on background threads by Flux.
pub trait AgentFactory: Send + Sync {
    /// Static metadata (ID, names, icon, brand color, install commands, process names).
    fn descriptor(&self) -> &AgentDescriptor;

    /// Feature matrix supported by this agent.
    fn capabilities(&self) -> &Capabilities;

    /// Agent-specific settings rendered in Settings -> Agents -> `<Agent>`.
    fn settings_schema(&self) -> &[SettingField];

    /// Default modes known statically for this agent before a session handshake arrives.
    fn default_modes(&self) -> Vec<ModeOption> {
        Vec::new()
    }

    /// Default effort levels known statically for this agent.
    fn default_efforts(&self) -> Vec<EffortOption> {
        Vec::new()
    }

    /// Allocates a client-side session ID before spawning a new session when supported (e.g.
    /// Claude's `--session-id <uuid>` so remote plugins can address the session before turn 1).
    fn new_session_id(&self) -> Option<String> {
        None
    }

    /// Whether a session can run without saving its conversation to disk
    /// ([`SessionStartOptions::ephemeral`]).
    fn supports_ephemeral_sessions(&self) -> bool {
        false
    }

    /// Whether this agent is allowed to run private/hidden-chat automation steps.
    ///
    /// Defaults to `true`. Agents whose CLI may persist private artifacts outside deleted sessions
    /// (ADR-046: Codex did until hidden sessions got a private state directory) override this to
    /// `false`.
    fn supports_private_sessions(&self) -> bool {
        true
    }

    /// How long the agent waits for the answer of one MCP tool, when that is less than a person may
    /// take to answer a question: Flux ends such a call itself, before the agent forgets it.
    fn tool_call_limit(&self) -> Option<Duration> {
        None
    }

    /// Preferred shell executable for `!` commands run in this agent's sessions (`None` uses the
    /// platform default [`crate::shell::user_shell`]).
    fn shell_program(&self) -> Option<String> {
        None
    }

    /// Checks whether the CLI is installed, its version, authentication state, and available
    /// models/modes.
    fn probe(&self, settings: &AgentSettings) -> AgentStatus;

    /// The models and slash commands a new session in `cwd` will offer, asked of the CLI without
    /// starting a conversation: a draft shows them before its process starts. `None` — the agent
    /// can't tell without one (ACP lists its commands only after `session/new`, which saves a
    /// conversation). Blocks: call it off the UI thread.
    fn session_catalog(&self, _settings: &AgentSettings, _cwd: &Path) -> Option<SessionCatalog> {
        None
    }

    /// Resolves the effective outbound network route used by this agent (combining
    /// `settings.proxy` with any CLI-specific proxy config and system environment).
    fn effective_route(&self, settings: &AgentSettings) -> RouteKey;

    /// Command to run in Flux's terminal to sign in, if supported.
    fn login_command(&self, settings: &AgentSettings) -> Option<TerminalCommand>;

    /// Signs out of the agent account, if supported.
    fn logout(&self, _settings: &AgentSettings) -> Result<(), AgentError> {
        Err(AgentError::Unsupported("logout"))
    }

    /// Command to reopen `session_id` (or start a fresh interactive session when `None`) in Flux's
    /// integrated terminal, if supported.
    fn terminal_resume_command(
        &self,
        _settings: &AgentSettings,
        _cwd: &Path,
        _session_id: Option<&str>,
    ) -> Option<TerminalCommand> {
        None
    }

    /// Starts or resumes a live session, returning the connection handle and its event stream.
    fn start_session(
        &self,
        options: SessionStartOptions,
    ) -> Result<(Box<dyn AgentConnection>, UnboundedReceiver<AgentEvent>), AgentError>;

    /// Lists saved sessions for `cwd`, most recent first.
    fn list_sessions(
        &self,
        _settings: &AgentSettings,
        _cwd: &Path,
    ) -> Result<Vec<SavedSession>, AgentError> {
        Ok(Vec::new())
    }

    /// Loads a saved session's transcript into a [`Session`] without starting a turn.
    fn load_session(
        &self,
        _settings: &AgentSettings,
        _cwd: &Path,
        _session_id: &str,
    ) -> Result<Session, AgentError> {
        Err(AgentError::Unsupported("history"))
    }

    /// Deletes a saved session from the agent's storage.
    fn delete_session(
        &self,
        _settings: &AgentSettings,
        _cwd: &Path,
        _session_id: &str,
    ) -> Result<(), AgentError> {
        Err(AgentError::Unsupported("delete_session"))
    }

    /// Looks up the parent entry UUID of `message_uuid` in a saved session for edit-and-resend:
    /// `Ok(Some(Some(parent)))` — resume at `parent`, `Ok(Some(None))` — message opened the
    /// conversation, `Ok(None)` — message not found in the saved record.
    fn message_parent(
        &self,
        _settings: &AgentSettings,
        _cwd: &Path,
        _session_id: &str,
        _message_uuid: &str,
    ) -> Result<Option<Option<String>>, AgentError> {
        Err(AgentError::Unsupported("edit_and_resend"))
    }

    /// One-shot prompt with no tools and no persisted history (e.g. commit message generation).
    /// When `model` is `None`, the factory picks its fast model suitable for short utility prompts.
    /// Must terminate promptly when `stop` becomes `true`.
    fn ask(
        &self,
        _settings: &AgentSettings,
        _cwd: &Path,
        _prompt: &str,
        _model: Option<&str>,
        _stop: &AtomicBool,
    ) -> Result<String, AgentError> {
        Err(AgentError::Unsupported("one_shot_ask"))
    }

    /// Standalone subscription quota check without an active session (e.g. `/usage` in remote bot
    /// or console refresh).
    fn fetch_limits(&self, _settings: &AgentSettings) -> Result<Option<RateLimits>, AgentError> {
        Ok(None)
    }
}
