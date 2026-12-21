//! What the agents hand the rest of the window: the events of a session, the hub of the window's
//! sessions, a chat and the console, the session the console acts on, how full a limit is, a
//! message field's start with its attachments, and the sessions open in a project.

/// The enums, one per file.
mod enums {
    pub(super) mod call_end;
    pub(super) mod claude_chat_event;
    pub(super) mod claude_console_event;
    pub(super) mod claude_store_event;
    pub(super) mod limit_level;
    pub(super) mod session_event;
    pub(super) mod session_ref;
}
/// The structs, one per file.
mod structs {
    pub(super) mod attachment;
    pub(super) mod card_shown;
    pub(super) mod flow_tool_filter;
    pub(super) mod hub_host;
    pub(super) mod open_sessions;
    pub(super) mod plugin_session_action;
    pub(super) mod plugin_tool;
    pub(super) mod session_draft;
    pub(super) mod step_output;
}
/// The traits, one per file.
mod traits {
    pub(super) mod agent_plugin_host;
    pub(super) mod session_tool_host;
}

pub use enums::call_end::CallEnd;
pub(crate) use enums::claude_chat_event::ClaudeChatEvent;
pub(crate) use enums::claude_console_event::ClaudeConsoleEvent;
pub(crate) use enums::claude_store_event::ClaudeStoreEvent;
pub(crate) use enums::limit_level::LimitLevel;
pub(crate) use enums::session_event::SessionEvent;
pub(crate) use enums::session_ref::SessionRef;
pub(crate) use structs::attachment::Attachment;
pub use structs::card_shown::CardShown;
pub use structs::flow_tool_filter::FlowToolFilter;
pub(crate) use structs::hub_host::HubHost;
pub(crate) use structs::open_sessions::OpenSessions;
pub use structs::plugin_session_action::PluginSessionAction;
pub use structs::plugin_tool::PluginTool;
pub(crate) use structs::session_draft::SessionDraft;
pub use structs::step_output::StepOutput;
pub use traits::agent_plugin_host::AgentPluginHost;
pub use traits::session_tool_host::SessionToolHost;
