//! The project's sessions: "Resume Session…" — `/resume` in the message field, the palette, the
//! clock in the console's header — lists the saved sessions of the project, the terminal's and
//! Flux's alike, in a popup ([`SessionsPopup`]); the chosen one comes back in a tab, its
//! conversation read from the transcript.
//!
//! The sessions stand under the days of their last activity; the filter looks into the titles, the
//! first prompts and the branches. The ones open in this window are marked: choosing one brings its
//! chat into sight where it is. The archived ones show behind a switch. A session is archived or
//! deleted on its row (⌘⌫ deletes the selected one): after a question, its transcript and its
//! folder go to the Trash; an open one is closed first.

/// Structs, one per file.
mod structs {
    pub(super) mod sessions_popup;
}
/// Methods, trait implementations and free functions.
mod implementations {
    pub(super) mod popup;
    mod popup_view;
    mod sessions_popup;
}

use implementations::popup::{RESELECT, open_ids};
pub use implementations::popup::{init, resume};
pub use structs::sessions_popup::SessionsPopup;
