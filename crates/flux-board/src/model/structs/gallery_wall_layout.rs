use crate::model::enums::gallery_wall_row::GalleryWallRow;

/// Virtualized wall geometry: flat rows for `gpui::list` plus a lookup map for keyboard navigation.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GalleryWallLayout {
    pub rows: Vec<GalleryWallRow>,
    /// For each `filtered_index`, `(row_index, column_index)` inside `rows`.
    pub card_positions: Vec<(usize, usize)>,
}
