//! Hover: the type and documentation of the symbol under the mouse (after a pause) or at the cursor
//! (F1), with the diagnostics at that place on top. Under the problems, as in JetBrains' error
//! tooltip: the server's best fix, "Fix with Claude" (a new session) and "More actions · ⌥↵" (the
//! context actions there).
//! F2 / ⇧F2 show the problem they go to in the same popup, without the documentation.
//!
//! A mouse popup stays while the mouse is over its symbol or over the popup itself; when it leaves
//! both, the popup hides after a moment (time to cross the gap to the popup). An edit, a cursor
//! movement, the editor losing focus, or Esc hide any popup; F1 again hides the one it showed.
//!
//! With ⌘ held, the word under the mouse is drawn as a link (underline, pointing hand): ⌘-click
//! goes to its definition (`navigation::cmd_click`). A plugin's link (part 10.3, `TRACK-142`) comes
//! before the word: ⌘-click goes to its plugin, and the popup over it starts with the plugin's
//! tooltip ([`flux_base::links`]).

/// The enums, one per file.
mod enums {
    pub(super) mod trigger;
}
/// The structs, one per file.
mod structs {
    pub(super) mod content;
    pub(super) mod hover_state;
    pub(super) mod pending;
    pub(super) mod popup;
    pub(super) mod shown;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    pub(super) mod editor_hooks;
    pub(super) mod hiding;
    pub(super) mod hover_keys;
    pub(super) mod hover_requests;
    pub(super) mod links;
    pub(super) mod popup;
    pub(super) mod popup_drawing;
    pub(super) mod problems;
}

pub use implementations::editor_hooks::extend_key_context;
pub use implementations::editor_hooks::mouse_moved;
pub use implementations::editor_hooks::text_changed;
pub use implementations::hover_keys::actions;
pub use implementations::hover_keys::init;
pub use implementations::hover_requests::show_problem;
pub use implementations::links::plugin_link_at;
pub use implementations::popup_drawing::render;
pub use structs::hover_state::HoverState;

use enums::trigger::Trigger;
use implementations::hiding::{is_visible, schedule_hide, watch_mouse};
use implementations::hover_requests::{position_under, show, show_at_cursor};
use implementations::links::{open_link_at_caret, render_link, request_link_tooltip, update_link};
use implementations::problems::problem_sections;
use structs::content::Content;
use structs::pending::Pending;
use structs::popup::Popup;
use structs::shown::Shown;
