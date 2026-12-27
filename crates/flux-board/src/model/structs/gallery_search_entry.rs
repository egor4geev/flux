/// Pre-folded lowercase text fields for one saved board, avoiding per-keystroke allocations.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GallerySearchEntry {
    pub title_lower: String,
    pub search_lower: String,
    pub meta_lower: String,
}
