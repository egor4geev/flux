use gpui::{Corner, Pixels, Point};

/// Where the popup of a change stands, while the change is in view.
pub(in crate::editor::ui::git_gutter) struct Place {
    /// The top of the change's first line (window coordinates).
    pub(in crate::editor::ui::git_gutter) line_y: Pixels,
    pub(in crate::editor::ui::git_gutter) corner: Corner,
    pub(in crate::editor::ui::git_gutter) position: Point<Pixels>,
    /// The room for the old lines.
    pub(in crate::editor::ui::git_gutter) room: Pixels,
}
