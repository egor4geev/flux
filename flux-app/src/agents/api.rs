//! What the agents hand the rest of the window: the events of a session, the hub of the window's
//! sessions, a chat and the console, the session the console acts on, how full a limit is, a
//! message field's start with its attachments, and the sessions open in a project.

/// The enums, one per file.
mod enums {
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
    pub(super) mod hub_host;
    pub(super) mod open_sessions;
    pub(super) mod session_draft;
}

pub(crate) use enums::claude_chat_event::ClaudeChatEvent;
pub(crate) use enums::claude_console_event::ClaudeConsoleEvent;
pub(crate) use enums::claude_store_event::ClaudeStoreEvent;
pub(crate) use enums::limit_level::LimitLevel;
pub(crate) use enums::session_event::SessionEvent;
pub(crate) use enums::session_ref::SessionRef;
pub(crate) use structs::attachment::Attachment;
pub(crate) use structs::hub_host::HubHost;
pub(crate) use structs::open_sessions::OpenSessions;
pub(crate) use structs::session_draft::SessionDraft;
