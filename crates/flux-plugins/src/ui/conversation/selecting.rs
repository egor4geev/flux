//! Selecting messages (API 0.5, part 5), as the messengers do: "Select" in a message's menu
//! (Flux's own, where the conversation has `selection-actions`) starts it with that message. A
//! click on a message then selects or clears it, a ⇧-click selects the run from the message
//! clicked last up to it (across days; what can't be selected left out), ⌘A every loaded one; Esc,
//! the bar's × or clearing the last one ends it. Notices and advertisements can't be selected.
//!
//! While selecting, every row has a circle at its left edge (the feed's column moves aside for
//! it, so the messages are laid out again once on the way in and once on the way out) — a check
//! in the accent for a selected one, whose row has the selection's tint across the feed — and a
//! cover over the row takes its clicks: a picture doesn't open, a link isn't followed, a button
//! isn't pressed, the hover bar doesn't show; the wheel goes through, so the feed scrolls and
//! loads on. The bot's keyboard and the field give way to the selection's bar, as tall as the
//! field: the count, the plugin's actions (`selection-action(id, the messages in the feed's
//! order)`, which ends the selection), Flux's own Copy — each message's text under its author
//! and time, as Telegram copies them — and ×. Nothing here asks for frames.

/// The structs, one per file.
mod structs {
    pub(super) mod selection_state;
}
/// Methods, trait implementations and free functions.
mod implementations {
    pub(super) mod conversation;
    pub(super) mod selection;
    mod selection_state;
}

pub(super) use implementations::conversation::CHECK_SPACE;
pub(super) use implementations::selection::{copied_text, selectable};
pub(super) use structs::selection_state::Selecting;
