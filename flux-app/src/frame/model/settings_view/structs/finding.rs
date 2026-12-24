use crate::frame::model::settings_view::Hit;

/// What was found on a page.
pub(in crate::frame) struct Finding {
    /// The page's place among the searched ones.
    pub(in crate::frame) page: usize,
    /// The best answers first.
    pub(in crate::frame) hits: Vec<Hit>,
}
