//! The tour's pictures: the Flux window drawn small in the chosen theme, its look (Islands or
//! Flat) and the interface language, with the slide's subject on top — the search popup, a problem
//! and its fixes, the tool windows (here); version control and Claude Code
//! ([`super::scenes_vcs`]).
//!
//! A picture is a function of its show's `progress` (0 — before the keys are pressed, 1 — after):
//! the guide drives the show ([`super::tour::Tasks`]) and asks for frames while it runs, so a
//! picture has no state of its own and any moment of it can be drawn (and screenshot).
//!
//! The pieces of the window — its tree, an editor with tabs, a popup — are drawn by the helpers
//! here, so every picture is the same window; a picture puts its own popups over the window
//! ([`mini_window`] is positioned: `.child(popup.absolute()…)`), at the places the text of
//! [`COLOR_RS`] gives them ([`code_x`], [`code_y`]).

/// The structs, one per file.
mod structs {
    pub(super) mod tree_row;
}
/// The code: the pictures and their sizes, the sample project, the shows of the search, the problem
/// and the tool windows, the small window and its islands, the lines of code, popups, colors and
/// easing.
mod implementations {
    pub(super) mod code_lines;
    pub(super) mod easing;
    pub(super) mod mini_window;
    pub(super) mod opaque_colors;
    pub(super) mod pictures;
    pub(super) mod popups;
    pub(super) mod problem_show;
    pub(super) mod sample_project;
    pub(super) mod search_show;
    pub(super) mod tool_windows_show;
    mod tree_row;
}

use implementations::code_lines::code_lines_marked;
pub use implementations::code_lines::{CodeLine, code_lines, code_x, code_y};
pub use implementations::easing::phase;
use implementations::mini_window::editor_island_marked;
pub use implementations::mini_window::{
    content_left, editor_island, island, island_gap, launchpad_center, mini_window,
    mini_window_with, tree,
};
pub use implementations::opaque_colors::{opaque, opaque_over};
pub use implementations::pictures::{
    LAUNCHPAD_WIDTH, SCENE_CODE, SCENE_HEIGHT, SCENE_LINE_HEIGHT, SCENE_TEXT, SCENE_WIDTH,
    TABS_HEIGHT, TITLE_HEIGHT, scene,
};
pub use implementations::popups::popup;
use implementations::popups::ring;
use implementations::problem_show::problem;
pub use implementations::sample_project::{COLOR_RS, COLOR_RS_FIRST};
use implementations::sample_project::{PROBLEM_COLUMN, PROBLEM_LINE, PROBLEM_WORD, project_rows};
use implementations::search_show::search;
use implementations::tool_windows_show::windows;
pub use structs::tree_row::TreeRow;
