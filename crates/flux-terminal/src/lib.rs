//! Terminals: the terminal panel with its tabs and splits, a terminal's view and drawing, links and search in the
//! output.
//!
//! By layers: what other domains get (`api`), the actions and their keys (`actions`), logic without a window
//! (`model`), and the views (`ui`); the shell itself runs in flux-term.

/// The actions of a terminal, a tab's panes and the panel, and their key bindings.
pub mod actions;
/// The events, links and specs the terminal hands the rest of the window.
pub mod api;
/// Decisions without a window: the pane tree, the current search match, input, the palette, what the menu offers,
/// what the tabs are called, what is asked and said when a program ends or doesn't start.
mod model {
    pub(crate) mod closing;
    pub(crate) mod exit_text;
    pub(crate) mod fit;
    pub(crate) mod input;
    pub(crate) mod palette;
    pub(crate) mod pane_menu;
    pub(crate) mod panes;
    pub(crate) mod search;
    pub(crate) mod start_failure;
    pub(crate) mod tab_names;
}
/// Views and elements: a terminal and its drawing, links and search bar, a tab's panes, the panel.
mod ui {
    pub(crate) mod element;
    pub(crate) mod failure_card;
    pub(crate) mod group;
    pub(crate) mod links;
    pub(crate) mod panel;
    pub(crate) mod search;
    pub(crate) mod view;
}

pub use actions::init;
pub use ui::group::{TerminalGroup, confirm_terminate};
pub use ui::panel::TerminalPanel;
pub use ui::view::TerminalView;
