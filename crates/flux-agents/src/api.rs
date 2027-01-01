//! What the agents hand the rest of the window: the events of a session, the hub of the window's
//! sessions, a chat and the console, the session the console acts on, how full a limit is, a
//! message field's start with its attachments, the sessions open in a project; what the user is
//! asked before Flux's own tools act ([`ToolApproval`]) and what an agent runs in the window
//! ([`LiveRun`]).

/// The enums, one per file.
mod enums {
    pub(super) mod agent_chat_event;
    pub(super) mod agent_console_event;
    pub(super) mod agent_store_event;
    pub(super) mod approval_fact;
    pub(super) mod approval_refusal;
    pub(super) mod call_end;
    pub(super) mod composer_event;
    pub(super) mod grant_scope;
    pub(super) mod limit_level;
    pub(super) mod live_run_action;
    pub(super) mod live_run_id;
    pub(super) mod live_run_state;
    pub(super) mod session_event;
    pub(super) mod session_ref;
    pub(super) mod taint_source;
}
/// The structs, one per file.
mod structs {
    pub(super) mod approval_grant;
    pub(super) mod attachment;
    pub(super) mod blocked_call;
    pub(super) mod card_shown;
    pub(super) mod flow_tool_filter;
    pub(super) mod hub_host;
    pub(super) mod live_run;
    pub(super) mod open_sessions;
    pub(super) mod plugin_session_action;
    pub(super) mod plugin_tool;
    pub(super) mod session_draft;
    pub(super) mod step_output;
    pub(super) mod tool_approval;
}
/// The code of the types here.
mod implementations {
    mod approval_refusal;
    mod taint_source;
    mod tool_approval;
}
/// The traits, one per file.
mod traits {
    pub(super) mod agent_plugin_host;
    pub(super) mod session_tool_host;
}

pub use enums::agent_chat_event::AgentChatEvent;
pub use enums::agent_console_event::AgentConsoleEvent;
pub use enums::agent_store_event::AgentStoreEvent;
pub use enums::approval_fact::ApprovalFact;
pub use enums::approval_refusal::ApprovalRefusal;
pub use enums::call_end::CallEnd;
pub use enums::composer_event::ComposerEvent;
pub use enums::grant_scope::GrantScope;
pub use enums::limit_level::LimitLevel;
pub use enums::live_run_action::LiveRunAction;
pub use enums::live_run_id::LiveRunId;
pub use enums::live_run_state::LiveRunState;
pub use enums::session_event::SessionEvent;
pub use enums::session_ref::SessionRef;
pub use enums::taint_source::TaintSource;
pub use structs::approval_grant::ApprovalGrant;
pub use structs::attachment::Attachment;
pub use structs::blocked_call::BlockedCall;
pub use structs::card_shown::CardShown;
pub use structs::flow_tool_filter::FlowToolFilter;
pub use structs::hub_host::HubHost;
pub use structs::live_run::LiveRun;
pub use structs::open_sessions::OpenSessions;
pub use structs::plugin_session_action::PluginSessionAction;
pub use structs::plugin_tool::PluginTool;
pub use structs::session_draft::SessionDraft;
pub use structs::step_output::StepOutput;
pub use structs::tool_approval::ToolApproval;
pub use traits::agent_plugin_host::AgentPluginHost;
pub use traits::session_tool_host::SessionToolHost;
