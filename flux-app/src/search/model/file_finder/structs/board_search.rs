use flux_board::gallery::{GalleryMatch, GallerySearchEntry, SavedBoardSummary};

/// A snapshot for one invocation of the picker. Only the stable id leaves it on confirmation.
#[derive(Default)]
pub(in crate::search) struct BoardSearch {
    pub(in crate::search::model::file_finder) boards: Vec<SavedBoardSummary>,
    pub(in crate::search::model::file_finder) index: Vec<GallerySearchEntry>,
    pub(in crate::search::model::file_finder) results: Vec<GalleryMatch>,
    pub(in crate::search::model::file_finder) near: usize,
}
