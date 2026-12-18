//! Reactions (API 0.5, FluxGram part 5): the chips under a message — the emoji and the count, the
//! user's own in the accent — and the row of the reactions the user may put (`conversation-spec.
//! reactions`). The message's hover bar has a ☺ for it: the row opens over the ☺ as the design
//! system's popups do, the emoji at a comfortable size; when there are more than [`ROW`] a ⌄ at
//! its end opens all of them as a grid that scrolls. A click on one of them — or on a chip under
//! a message whose emoji is in the list (those have a hover state) — comes as
//! `reaction-toggled(message, emoji)`: the plugin puts the user's own, or takes it back. Paid and
//! custom reactions the plugin leaves out of the list are only shown.
//!
//! The row is drawn only while it is open; nothing asks for frames.
//!
//! [`ROW`]: crate::plugins::ui::conversation::reactions::implementations::conversation::ROW

/// The structs, one per file.
mod structs {
    pub(super) mod reacting;
}
/// Methods, trait implementations and free functions.
mod implementations {
    pub(super) mod choices;
    pub(super) mod conversation;
}

use implementations::choices::{reacts, shown};
pub(super) use structs::reacting::Reacting;
