//! The start screen, shown in a window with no open documents: the current project, quick actions
//! with their shortcuts, and recent projects. The logo, version, and license live in Settings →
//! About ([`crate::frame::settings_view`]).
//!
//! Actions are dispatched to the window (`window.dispatch_action`), the same ones the keys trigger;
//! a recent project is opened with the [`OpenProject`](crate::workspace::OpenProject) action. The screen has no state: everything
//! it shows is passed in by the Workspace ([`StartScreen`]).
//!
//! It comes in once each time it shows: the card, the column titles, then the rows one after
//! another, each sliding up a little as it fades in ([`motion::Appear`](crate::base::motion::Appear)).

/// The structs, one per file.
mod structs {
    pub(super) mod quick_action;
}
/// Methods, trait implementations and free functions.
mod implementations {
    pub(super) mod drawing;
    pub(super) mod paths;
}

pub(crate) use crate::frame::api::StartScreen;
pub(crate) use implementations::drawing::render;
pub(crate) use implementations::paths::{display_name, shorten_path};
use structs::quick_action::QuickAction;
