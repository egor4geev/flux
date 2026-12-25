//! The workflow builder chat («Сборка с Claude / Gemini», ADR-045 part 4): a real agent session
//! in a panel next to the canvas. The agent asks what is unclear, proposes versions of the
//! workflow in a fenced ```flux-flow block, and each version lands on the canvas at once (one
//! undoable step); what Flux could not apply goes back to the agent (twice at most in a row).
//!
//! - The session is a flow session's sandbox ([`FlowSessionPolicy`], read-only: no edits, no
//!   shell, plugin tools only without writes) the user writes into
//!   ([`AgentSession::new_builder`]); it runs in a scratch folder, so it never shows in a
//!   project's session history, and the instructions go to the system prompt.
//! - One chat per workflow while Flux runs: closing the panel keeps it, the workflow's deletion
//!   ends it, an idle process closes after `IDLE_CLOSE` (the next message starts it again).
//! - When the user changed the canvas since the agent's last version, the next message carries
//!   the workflow as it is now, unseen in the chat ([`BuilderLink`]).
//!
//! [`FlowSessionPolicy`]: flux_agents::session::FlowSessionPolicy
//! [`AgentSession::new_builder`]: flux_agents::session::AgentSession::new_builder

/// The structs, one per file.
mod structs {
    pub(super) mod builder_link;
    pub(super) mod builder_session;
    pub(super) mod choose_builder_agent;
    pub(super) mod step_chat;
}
/// Methods, trait implementations and free functions.
mod implementations {
    pub(super) mod agent_choice;
    pub(super) mod agent_setup;
    mod builder_session;
    mod flows_view;
    pub(super) mod messages;
}

use implementations::agent_setup::{builder_dir, builder_effort, builder_factory};
use implementations::messages::{flow_json, hidden_context, short_reason, trn_blocks};
pub(in crate::ui) use structs::builder_link::BuilderLink;
pub(in crate::ui) use structs::builder_session::BuilderChat;
use structs::choose_builder_agent::ChooseBuilderAgent;
pub(in crate::ui) use structs::step_chat::StepChat;
