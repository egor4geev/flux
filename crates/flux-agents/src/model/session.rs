//! One coding-agent conversation of the window: an [`flux_agent::AgentConnection`] driven by an
//! [`flux_agent::AgentFactory`] and the shared session model ([`flux_agent::Session`]). The chat
//! reads the model and calls the methods here; what changed comes out as [`SessionEvent`]s.
//!
//! The backend starts with the session (or when a resumed tab comes into sight / the user writes)
//! and restarts with `resume = true` when the user writes after it exited. Every blocking request
//! of the agent (permissions, edits, questions, plan approval) waits for the user; Flux MCP tools
//! wait for the window ([`SessionEvent::ToolCall`] -> [`AgentSession::answer_tool`]); post-edit
//! LSP diagnostics wait for [`SessionEvent::EditHook`] -> [`AgentSession::answer_edit_hook`].
//!
//! Stop ([`AgentSession::interrupt`]) asks the agent to end its turn; a turn that goes on loses its
//! process, and the next message resumes the conversation.
//!
//! `!` commands ([`AgentSession::run_shell`]) run in the project's root through the user's shell
//! with the login shell's environment; when one ends and the agent is idle, its output is handed
//! to the agent (as quiet context when `Capabilities::shell_context_without_turn` is true).
//!
//! Country guard ([`flux_base::region_guard`]): nothing starts or sends unless the country check
//! allows it; a block kills the backend process at once and returns unsent messages via
//! [`SessionEvent::Unsent`].

/// Enums, one per file.
mod enums {
    pub(super) mod history_state;
    pub(super) mod interrupted_by;
    pub(super) mod ready_title_action;
    pub(super) mod rename_action;
    pub(super) mod session_origin;
    pub(super) mod stop_press;
    pub(super) mod subagent_launch;
}
/// Structs, one per file.
mod structs {
    pub(super) mod after_read;
    pub(super) mod agent_prompt;
    pub(super) mod agent_session;
    pub(super) mod edit_point;
    pub(super) mod flow_session_policy;
    pub(super) mod held_send;
    pub(super) mod noop_session_tools;
    pub(super) mod region_wait;
    pub(super) mod remote_photo;
    pub(super) mod restart;
    pub(super) mod session_history;
    pub(super) mod shell_run;
    pub(super) mod stopping;
    pub(super) mod subagent_policy;
    pub(super) mod taint;
    pub(super) mod title_state;
    pub(super) mod tool_approvals;
    pub(super) mod unload_facts;
    pub(super) mod waiting_approval;
}
/// Methods, trait implementations and free functions.
mod implementations {
    pub(super) mod agent_prompt;
    mod agent_session;
    pub(super) mod agent_tools;
    pub(super) mod attachments;
    mod board;
    mod connection;
    mod editing;
    mod flow_session_policy;
    mod limits;
    mod mailbox;
    mod mcp;
    mod noop_session_tools;
    pub(super) mod permissions;
    mod remote_photo;
    mod session_history;
    pub(super) mod shell_output;
    mod startup;
    pub(super) mod stopping;
    mod subagent;
    pub(super) mod taint;
    mod title_state;
    mod tool_approvals;
    pub(super) mod unloading;
}

pub use crate::api::{Attachment, SessionDraft, SessionEvent};
pub(crate) use enums::history_state::HistoryState;
use enums::interrupted_by::InterruptedBy;
use enums::ready_title_action::ReadyTitleAction;
use enums::rename_action::RenameAction;
pub(crate) use enums::session_origin::SessionOrigin;
use enums::stop_press::StopPress;
use enums::subagent_launch::SubagentLaunch;
pub(crate) use implementations::agent_prompt::SUBAGENT_CONTEXT;
pub(crate) use implementations::agent_prompt::restore_mailbox_prompts;
use implementations::agent_tools::is_web_tool;
pub use implementations::attachments::*;
use implementations::shell_output::keep;
use implementations::stopping::of_the_user;
use implementations::taint::ended_step;
use implementations::unloading::may_unload;
pub(crate) use implementations::unloading::*;
use structs::after_read::AfterRead;
use structs::agent_prompt::AgentPrompt;
pub use structs::agent_session::AgentSession;
pub use structs::agent_session::HiddenContext;
pub use structs::edit_point::EditPoint;
pub use structs::flow_session_policy::FlowSessionPolicy;
use structs::held_send::HeldSend;
use structs::noop_session_tools::NoopSessionTools;
use structs::region_wait::RegionWait;
use structs::remote_photo::RemotePhoto;
use structs::restart::Restart;
use structs::session_history::History;
use structs::shell_run::ShellRun;
use structs::stopping::Stopping;
pub use structs::subagent_policy::SubagentPolicy;
use structs::taint::Taint;
use structs::title_state::TitleState;
use structs::tool_approvals::ToolApprovals;
use structs::unload_facts::UnloadFacts;
use structs::waiting_approval::WaitingApproval;
