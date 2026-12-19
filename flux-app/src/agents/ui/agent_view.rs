//! A subagent's conversation on the chat's place (part 10.2, the mockup the author approved):
//! «Watch» / «Open» on a subagent's card shows what it does — live, with the same groups and cards
//! as the session's conversation — under a bar of crumbs «← session › Agent · its task» with its
//! totals and Stop, its task from Claude on top, and a line at the bottom: that Claude waits for it
//! (or what it answered), Esc to go back. A subagent of the subagent opens deeper; Esc goes up one
//! level, the crumbs anywhere. The session's conversation keeps its place meanwhile: each level has
//! its own list ([`TranscriptState`](crate::agents::transcript::TranscriptState) with a scope).
//!
//! Under it, a message field of its own: the CLI takes no message for a subagent, so it goes to
//! Claude, who passes it on with SendMessage (`agents::composer::AgentTarget`, `PROTOCOL.md` §10.1).

/// Structs, one per file.
mod structs {
    pub(super) mod subagent_view;
}
/// Methods, trait implementations and free functions.
mod implementations {
    mod claude_chat;
    pub(super) mod header;
    pub(super) mod navigation;
}

use implementations::header::agent_target;
pub use implementations::header::render_footer;
pub use implementations::header::render_header;
pub use implementations::navigation::*;
pub use structs::subagent_view::AgentView;
