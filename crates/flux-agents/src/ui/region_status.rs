//! The country check in sight (part «Флаг страны», wiki ADR-041): the flag in the status bar and
//! its popover, the notifications of a block and of its end. The guard itself —
//! [`flux_base::region_guard`]; the console's banner ([`crate::console`]) and Settings → Claude
//! Code → Country Check (`frame::settings_view`) use the marks and words of this module.
//!
//! The status bar's item is a pill at its right end: the flag and the country's code, muted while
//! Claude may go, red while it is blocked (a warning sign and "?" when the country can't be told),
//! a pulsing globe while Flux asks. Its tooltip says where, when it was asked and what that means
//! for Claude. A press opens the popover above it, as the language servers' item does: the big
//! flag and the country's name, the address, what it means for Claude, when it was checked, Check
//! Again (↵) and Settings… (⌘,); Esc closes. A new answer (Check Again) fades its words in, the
//! state's color glides to its new tone and the popover's height to its new text
//! (`flux_base::motion`).

/// Structs, one per file.
mod structs {
    pub(super) mod region_popover;
}
/// Methods, trait implementations and free functions.
mod implementations {
    pub(super) mod bindings;
    pub(super) mod labels;
    pub(super) mod notifications;
    mod region_popover;
    pub(super) mod status_bar;
}

use implementations::bindings::CONTEXT;
pub(crate) use implementations::bindings::Dismiss;
pub use implementations::bindings::init;
pub(crate) use implementations::labels::pulse;
use implementations::labels::status_bar_verdict;
pub(crate) use implementations::labels::tooltip_text;
pub use implementations::labels::{ago, checked, flag, flag_chip, mark, place, state, tone};
pub use implementations::notifications::{event_notification, is_stop_notice_of};
pub use implementations::status_bar::{ANCHOR_GAP, WIDTH, status_item};
pub use structs::region_popover::RegionPopover;
