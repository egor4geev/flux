//! Dialogs of Flux: questions and messages drawn by the window in the design system instead of
//! macOS alerts (NSAlert) and gpui's gray fallback. [`ask`] takes a [`Dialog`] — a title, a
//! message, details in the code font (git's output), buttons with roles, "Don't ask again" — and
//! resolves to the answer. Plain `window.prompt` calls go through the same dialog: [`init`]
//! installs it as the window prompt builder. Only file panels (Open, Save As) stay native.
//!
//! gpui keeps one prompt per window: a second `window.prompt` replaces the first, whose answer is
//! lost. So a window has one `DialogLayer` with a queue: every prompt gets a small `Ticket`
//! view (gpui answers the prompt when the ticket emits), the layer keeps the tickets alive and
//! shows the dialogs one at a time, oldest first. When an answered ticket leaves gpui's slot empty
//! and more dialogs wait, the layer puts itself back with one more `window.prompt`.
//!
//! Motion (ADR-040): a dialog grows in as the workspace's dialogs do ([`motion::Appear::dialog`](crate::motion::Appear::dialog)),
//! over a backdrop that fades in; an answered one fades out and shrinks a little, inert. The answer
//! goes back at once: gpui empties its slot as it sends it, so the layer keeps a copy of the card
//! and puts itself back for the exit — with a ticket that keeps the focus where the answer left it
//! — and takes itself out when the exit ends. A dialog giving way to the next keeps the backdrop.
//!
//! Keys: ↵ and Space press the focused button (the main one at first), Esc — Cancel, Tab / ← → move
//! between the buttons, ⌘D — the destructive alternative of a dialog with a main button ("Don't
//! Save", as in macOS), ⌘C — copy the details.

/// The enums, one per file.
mod enums {
    pub(super) mod reattach;
}
/// The structs, one per file.
mod structs {
    pub(super) mod answered;
    pub(super) mod backdrop;
    pub(super) mod dialog;
    pub(super) mod dialog_answer;
    pub(super) mod dialog_button;
    pub(super) mod dialog_file;
    pub(super) mod dialog_layer;
    pub(super) mod dialog_point;
    pub(super) mod queued;
    pub(super) mod request;
    pub(super) mod ticket;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    pub(super) mod asking;
    pub(super) mod backdrop;
    pub(super) mod dialog;
    pub(super) mod dialog_layer;
    pub(super) mod ticket;
}

pub use implementations::asking::Cancel;
pub use implementations::asking::Confirm;
pub use implementations::asking::CopyDetails;
pub use implementations::asking::NextButton;
pub use implementations::asking::PressDanger;
pub use implementations::asking::PreviousButton;
pub use implementations::asking::ask;
pub use implementations::asking::ask_async;
#[cfg(feature = "scenario")]
pub use implementations::asking::build_with;
pub use implementations::asking::init;
pub use implementations::asking::is_open;
pub use structs::dialog::Dialog;
pub use structs::dialog_answer::DialogAnswer;
pub use structs::dialog_button::DialogButton;
pub use structs::dialog_file::DialogFile;
pub use structs::dialog_point::DialogPoint;

use enums::reattach::Reattach;
use implementations::asking::{LAYERS, REATTACH};
use structs::answered::Answered;
use structs::backdrop::Backdrop;
use structs::dialog_layer::DialogLayer;
use structs::queued::Queued;
use structs::request::Request;
use structs::ticket::Ticket;

pub use crate::api::ButtonRole;
