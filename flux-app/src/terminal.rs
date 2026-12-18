//! Terminals: the terminal panel with its tabs and splits, a terminal's view and drawing, links and search in the
//! output.
//!
//! By layers: what other domains get (`api`), the actions and their keys (`actions`), logic without a window
//! (`model`), and the views (`ui`); the shell itself runs in flux-term.

/// The actions of a terminal, a tab's panes and the panel, and their key bindings.
pub(crate) mod actions;
/// The events, links and specs the terminal hands the rest of the window.
pub(crate) mod api;
/// Decisions without a window: the pane tree, the current search match, input, the palette.
mod model {
    pub(crate) mod input;
    pub(crate) mod palette;
    pub(crate) mod panes;
    pub(crate) mod search;
}
/// Views and elements: a terminal and its drawing, links and search bar, a tab's panes, the panel.
mod ui {
    pub(crate) mod element;
    pub(crate) mod group;
    pub(crate) mod links;
    pub(crate) mod panel;
    pub(crate) mod search;
    pub(crate) mod view;
}

pub(crate) use actions::init;
pub(crate) use ui::group::TerminalGroup;
pub(crate) use ui::panel::TerminalPanel;
pub(crate) use ui::view::TerminalView;
