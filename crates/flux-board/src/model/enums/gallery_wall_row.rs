use crate::model::structs::gallery_packed_card::GalleryPackedCard;

/// One virtualized row in the gallery wall: either a date-group heading or a justified line of cards.
#[derive(Clone, Debug, PartialEq)]
pub enum GalleryWallRow {
    SectionHeader {
        label: String,
        count: usize,
        first: bool,
    },
    CardLine {
        items: Vec<GalleryPackedCard>,
        thumb_height: f32,
        has_data: bool,
        has_snippet: bool,
        gap: f32,
        row_gap: f32,
    },
}
