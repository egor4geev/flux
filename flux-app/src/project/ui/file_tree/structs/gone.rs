use std::time::Instant;

use flux_fs::tree::Row;

/// A row that went: drawn where it was, following the row that was above it, fading as the row
/// that was below it closes over it.
pub(in crate::project::ui::file_tree) struct Gone {
    pub(in crate::project::ui::file_tree) row: Row,
    /// The row above it that stayed (its index in the rows; `None`: it was at the top), and how
    /// many rows below that row it was drawn.
    pub(in crate::project::ui::file_tree) anchor: Option<usize>,
    pub(in crate::project::ui::file_tree) below: f32,
    /// The row below it that stayed (its index in the rows).
    pub(in crate::project::ui::file_tree) next: Option<usize>,
    pub(in crate::project::ui::file_tree) since: Instant,
}
