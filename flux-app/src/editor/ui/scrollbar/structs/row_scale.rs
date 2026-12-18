/// Where the lane puts rows: the track's top, and pixels of the lane per row.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(in crate::editor::ui::scrollbar) struct RowScale {
    pub(in crate::editor::ui::scrollbar) top: f32,
    /// The track's length: marks stay within it.
    pub(in crate::editor::ui::scrollbar) len: f32,
    pub(in crate::editor::ui::scrollbar) per_row: f32,
}
