/// One positioned card inside a justified [`GalleryWallRow::CardLine`](crate::model::enums::gallery_wall_row::GalleryWallRow::CardLine).
#[derive(Clone, Debug, PartialEq)]
pub struct GalleryPackedCard {
    /// Index into the current `filtered: Vec<GalleryMatch>` list.
    pub filtered_index: usize,
    /// Card width in logical pixels.
    pub width: f32,
    /// Thumbnail area height in logical pixels.
    pub thumb_height: f32,
}
