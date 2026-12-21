use crate::{AgentError, AgentId, Answer, ToolOutput, UserInput};

/// Live connection to one running agent session.
///
/// Implementations own the underlying child process and I/O threads (no async runtime required)
/// and push [`AgentEvent`]s through the receiver returned by [`AgentFactory::start_session`].
///
/// [`AgentEvent`]: crate::AgentEvent
/// [`AgentFactory::start_session`]: crate::AgentFactory::start_session
pub trait AgentConnection: Send {
    fn agent_id(&self) -> &AgentId;

    /// OS process ID of the agent child process, if any (used for diagnostics and force-stop).
    fn pid(&self) -> Option<u32>;

    /// Sends a user message (text and/or image attachments). Returns the message UUID when the
    /// agent tracks individual user messages (used for queue lifecycle and edit-and-resend).
    fn send(&self, input: UserInput) -> Result<Option<String>, AgentError>;

    /// Delivers `!` shell command output as quiet context without starting a turn (when `answer`
    /// is `false`) or asks the agent to respond to it (when `answer` is `true`).
    /// Agents where `Capabilities::shell_context_without_turn` is false return
    /// [`AgentError::Unsupported`].
    fn send_shell_context(
        &self,
        _command: &str,
        _stdout: &str,
        _stderr: &str,
        _exit_code: Option<i32>,
        _answer: bool,
    ) -> Result<(), AgentError> {
        Err(AgentError::Unsupported("shell_context_without_turn"))
    }

    /// Stops the active turn without tearing down the session.
    fn interrupt(&self) -> Result<(), AgentError>;

    /// Cancels a queued user message by its UUID (returned from [`Self::send`]).
    fn cancel_queued(&self, _uuid: &str) -> Result<(), AgentError> {
        Err(AgentError::Unsupported("cancel_queued"))
    }

    /// Answers a [`Pending`] request previously delivered via [`AgentEvent::PendingRequest`].
    ///
    /// [`Pending`]: crate::Pending
    /// [`AgentEvent::PendingRequest`]: crate::AgentEvent::PendingRequest
    fn answer(&self, request_id: &str, answer: Answer) -> Result<(), AgentError>;

    /// Answers a Flux/plugin MCP tool call delivered via [`AgentEvent::McpToolCall`].
    ///
    /// [`AgentEvent::McpToolCall`]: crate::AgentEvent::McpToolCall
    fn answer_tool(&self, _request_id: &str, _output: ToolOutput) -> Result<(), AgentError> {
        Err(AgentError::Unsupported("mcp_tools"))
    }

    /// Answers a post-edit LSP diagnostics hook delivered via [`AgentEvent::EditHook`].
    ///
    /// [`AgentEvent::EditHook`]: crate::AgentEvent::EditHook
    fn answer_edit_hook(
        &self,
        _request_id: &str,
        _diagnostics: Option<String>,
    ) -> Result<(), AgentError> {
        Err(AgentError::Unsupported("post_edit_diagnostics_hook"))
    }

    fn set_mode(&self, mode_id: &str) -> Result<(), AgentError>;

    /// Selects a model (`None` resets to the account/agent default).
    fn set_model(&self, model_id: Option<&str>) -> Result<(), AgentError>;

    /// Selects a thinking/effort level (`None` resets to the model default).
    fn set_effort(&self, _effort_id: Option<&str>) -> Result<(), AgentError> {
        Err(AgentError::Unsupported("effort"))
    }

    fn rename(&self, _title: &str) -> Result<(), AgentError> {
        Err(AgentError::Unsupported("rename_session"))
    }

    /// Stops a running background command or subagent task.
    fn stop_task(&self, _task_id: &str) -> Result<(), AgentError> {
        Err(AgentError::Unsupported("background_tasks"))
    }

    /// Triggers an asynchronous refresh of context window usage, if supported.
    fn refresh_context(&self) -> Result<(), AgentError> {
        Ok(())
    }

    /// Triggers an asynchronous refresh of subscription limits if supported on a live session.
    fn fetch_limits(&self) -> Result<(), AgentError> {
        Err(AgentError::Unsupported("rate_limits"))
    }

    /// Gracefully closes the session and stops its background process.
    fn close(&self);

    /// Immediately terminates the session process (e.g. country guard block). Defaults to
    /// [`Self::close`].
    fn kill(&self) {
        self.close();
    }
}
