//! The small pictures of Flux in the guide and in What's New, drawn in the colors of the theme: the
//! workspace a project opens with, and a window for each slide of the tour. They stand still; what a
//! tried key brings comes into view once.

/// The code: what the pictures are made of, the workspace, the tour's windows.
mod implementations {
    pub(super) mod parts;
    pub(super) mod tour_window;
    pub(super) mod workspace;
}

pub use implementations::tour_window::tour_window;
pub use implementations::workspace::workspace;
