//! A subagent's conversation on the chat's place (part 10.2, the mockup the author approved):
//! «Watch» / «Open» on a subagent's card shows what it does — live, with the same groups and cards
//! as the session's conversation — under the crumbs back («← session») and a card: who works on
//! what, how it goes, its totals, Stop. Its task from Claude is on top of the conversation. A
//! subagent of the subagent opens deeper; Esc goes up one level, the crumbs anywhere. The session's
//! conversation keeps its place meanwhile: each level has its own list
//! ([`TranscriptState`](crate::transcript::TranscriptState) with a scope).
//!
//! A subagent of another agent is a session of its own: its chat has the same top (`ui::chat`).
//!
//! Under it, a message field of its own: the CLI takes no message for a subagent, so it goes to
//! Claude, who passes it on with SendMessage (`agents::composer::AgentTarget`, `PROTOCOL.md` §10.1).

/// Structs, one per file.
mod structs {
    pub(super) mod head;
    pub(super) mod subagent_view;
}
/// Methods, trait implementations and free functions.
mod implementations {
    mod agent_chat;
    pub(super) mod head;
    pub(super) mod header;
    pub(super) mod navigation;
}

pub(crate) use implementations::head::{crumb, head_over, live_crumb, stop_button};
pub use implementations::header::render_footer;
pub use implementations::header::render_header;
use implementations::header::{agent_description, agent_target};
pub use implementations::navigation::*;
pub(crate) use structs::head::Head;
pub use structs::subagent_view::AgentView;
