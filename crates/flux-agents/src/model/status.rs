//! A Claude session's status at a glance (part 10.2): what works in it — a command, subagents,
//! background tasks —, whether it waits for the user or finished out of sight.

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
}
/// Methods, trait implementations and free functions.
mod implementations {
    pub(super) mod activity_text;
    mod glance;
    pub(super) mod overview;
    pub(super) mod turn_outcome;
}

pub use enums::glance_state::GlanceState;
pub(crate) use enums::line::Line;
pub use enums::tone::Tone;
pub(crate) use implementations::activity_text::activity;
#[cfg(test)]
use implementations::activity_text::host;
pub(crate) use implementations::activity_text::lines;
#[cfg(test)]
pub use implementations::activity_text::phrase;
pub use implementations::activity_text::phrase_for;
use implementations::overview::clip;
pub(crate) use implementations::overview::compact_elapsed;
pub use implementations::overview::glance;
pub(crate) use implementations::turn_outcome::{turn_failed, turn_stopped};
pub use structs::glance::Glance;
pub use structs::phrase::Phrase;
pub use structs::running::Running;
