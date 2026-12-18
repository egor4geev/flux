//! A Claude session's status at a glance (part 10.2): what works in it — a command, subagents,
//! background tasks —, whether it waits for the user or finished out of sight. Its pill in the
//! Claude window and its editor tab show a dot with badges ("⌨ 12 s", "agents 2"), the tooltip
//! tells the details, and a click on them shows the session at the place that works or waits.

/// Enums, one per file.
mod enums {
    pub(super) mod glance_state;
    pub(super) mod line;
    pub(super) mod tone;
}
/// Structs, one per file.
mod structs {
    pub(super) mod glance;
    pub(super) mod phrase;
    pub(super) mod running;
    pub(super) mod status_tooltip;
}
/// Methods, trait implementations and free functions.
mod implementations {
    pub(super) mod activity_text;
    mod claude_chat;
    mod glance;
    pub(super) mod indicators;
    pub(super) mod overview;
    mod status_tooltip;
}

pub use enums::glance_state::GlanceState;
use enums::line::Line;
pub use enums::tone::Tone;
pub(crate) use implementations::activity_text::activity;
#[cfg(test)]
use implementations::activity_text::host;
use implementations::activity_text::lines;
#[cfg(test)]
pub use implementations::activity_text::phrase;
pub use implementations::activity_text::phrase_for;
pub use implementations::indicators::dot;
pub use implementations::indicators::glyph;
pub use implementations::indicators::tooltip;
use implementations::overview::clip;
pub use implementations::overview::compact_elapsed;
pub use implementations::overview::glance;
pub use structs::glance::Glance;
pub use structs::phrase::Phrase;
pub use structs::running::Running;
use structs::status_tooltip::StatusTooltip;
