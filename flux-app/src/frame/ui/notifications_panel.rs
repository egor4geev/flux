//! The notification center: a popup at the bell of the status bar with everything the window's
//! notifications said — group by group, the group with the latest news first, with the time, the
//! kind, the body and the actions (disabled once expired). A filter by group, "Do Not Disturb" (no
//! cards pop up, all gathers here), "Mark All as Read", "Clear All", a way to the settings.
//!
//! Read state follows JetBrains: what arrives while the window is shown is read at once (the
//! counters on the launchpad and the status bar stay at zero), but stays highlighted as new until
//! the window is hidden — so opening the window shows what was missed.
//!
//! Keys (context "NotificationsPanel"): ↑/↓ select, ↵ runs the first action, ⌫ removes, Esc returns
//! to the editor, ⇧Esc hides the window. No shortcut opens it (as in JetBrains): the launchpad, the
//! bell in the status bar, the command palette.
//!
//! Motion: an entry that arrives while the window is shown fades in and drops into place
//! ([`arrival`]); a removed one fades out in its place, taking no input, while the gap it leaves
//! closes ([`Removed`]; Clear All — all of them together); another filter's list fades in. The
//! selection's color fades as the window gains or loses focus; the close button (over the time,
//! which fades out) and a row's hover fade in under the pointer.

/// The structs, one per file.
mod structs {
    pub(super) mod look;
    pub(super) mod menu;
    pub(super) mod notifications_panel;
    pub(super) mod removed;
}
/// Methods, trait implementations and free functions.
mod implementations {
    /// Sample notifications for screenshots of the window (the `scenario` feature):
    /// `action:notifications_panel::FillDemo`.
    #[cfg(feature = "scenario")]
    pub mod demo;
    pub(super) mod grouping;
    pub(super) mod key_bindings;
    pub(super) mod notifications_panel;
    pub(super) mod timestamps;
    pub(super) mod transitions;
}

pub(crate) use crate::frame::actions::SetFilter;
#[cfg(feature = "scenario")]
pub(crate) use implementations::demo;
use implementations::grouping::sort_by_group;
pub(crate) use implementations::key_bindings::{
    ClearAll, FocusEditor, Hide, MarkAllAsRead, OpenSettings, Remove, RunAction, SelectNext,
    SelectPrevious, Toggle, init,
};
use implementations::notifications_panel::CONTEXT;
use implementations::timestamps::format_time;
use implementations::transitions::{arrival, leaving_row, still_leaving};
use structs::look::Look;
use structs::menu::Menu;
pub(crate) use structs::notifications_panel::NotificationsPanel;
use structs::removed::Removed;
