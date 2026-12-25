//! The search in a Claude chat (⌘F, part 10.2), as in JetBrains' AI Chat: a bar at the top of the
//! chat; the matches in what the conversation shows — the user's messages, Claude's text, commands
//! and their output, the rows of Claude's steps, subagents' answers — marked, the current one
//! brighter. As in the terminal's search, the newest match comes first and ↵ goes to the one above
//! it (older), ⇧↵ to the one below; ⌘G / ⇧⌘G the same. A folded group of steps or a clipped output
//! opens when the current match is inside it. In a subagent's view it searches the subagent's
//! conversation. The case matters only when asked (⌥⌘C): a chat isn't code.
//!
//! The transcript draws the marks ([`SearchMarks`] in its state, `markdown::Marks` per entry); what
//! is counted here (`entry_texts`) is what it marks, in the same order.

/// Structs, one per file.
mod structs {
    pub(super) mod chat_search;
    pub(super) mod search_marks;
    pub(super) mod search_slide;
    pub(super) mod search_texts;
}
/// Methods, trait implementations and free functions.
mod implementations {
    mod agent_chat;
    pub(super) mod matching;
    pub(super) mod search_bar;
    mod search_slide;
    mod search_texts;
}

use implementations::matching::current_entry;
pub(crate) use implementations::matching::*;
pub use implementations::search_bar::actions;
pub use implementations::search_bar::render_bar;
pub use structs::chat_search::ChatSearch;
pub use structs::search_marks::SearchMarks;
pub use structs::search_slide::SearchSlide;
pub(crate) use structs::search_texts::SearchTexts;
