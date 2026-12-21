//! A Claude session's status in the window. Its pill in the Claude window and its editor tab show
//! a dot with badges ("⌨ 12 s", "agents 2"), the tooltip tells the details, and a click on them
//! shows the session at the place that works or waits.

/// Structs, one per file.
mod structs {
    pub(super) mod status_tooltip;
}
/// Methods, trait implementations and free functions.
mod implementations {
    mod claude_chat;
    pub(super) mod indicators;
    mod status_tooltip;
}

pub use implementations::indicators::{dot, glyph, tooltip};
use structs::status_tooltip::StatusTooltip;
