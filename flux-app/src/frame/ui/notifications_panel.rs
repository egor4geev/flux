//! The Notifications tool window — the journal of the window's notification center, in the island
//! on the right (as the Notifications tool window of JetBrains IDEs): newest first, with the time,
//! the kind, the group, the body and the actions (disabled once expired). A filter by group, "Mark
//! All as Read", "Clear All", a way to the settings.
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
//! which fades out), a row's hover and the resize handle fade in under the pointer.

/// The structs, one per file.
mod structs {
    pub(super) mod dragged_edge;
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
    mod dragged_edge;
    pub(super) mod key_bindings;
    pub(super) mod notifications_panel;
    pub(super) mod resize;
    pub(super) mod timestamps;
    pub(super) mod transitions;
}

pub(crate) use crate::frame::actions::SetFilter;
#[cfg(feature = "scenario")]
pub(crate) use implementations::demo;
pub(crate) use implementations::key_bindings::{
    ClearAll, FocusEditor, Hide, MarkAllAsRead, OpenSettings, Remove, RunAction, SelectNext,
    SelectPrevious, Toggle, init,
};
use implementations::notifications_panel::CONTEXT;
use implementations::resize::resize_handle;
use implementations::timestamps::format_time;
use implementations::transitions::{arrival, leaving_row, still_leaving};
use structs::dragged_edge::DraggedEdge;
use structs::look::Look;
use structs::menu::Menu;
pub(crate) use structs::notifications_panel::NotificationsPanel;
use structs::removed::Removed;
