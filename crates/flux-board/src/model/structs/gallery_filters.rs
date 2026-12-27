use crate::api::gallery::{BoardCategory, GallerySort, GalleryWhenFilter, ListColumn};
use crate::model::enums::gallery_project_filter::GalleryProjectFilter;

/// Active filter, search, and sort configuration of the gallery.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GalleryFilters {
    pub project: GalleryProjectFilter,
    pub category: Option<BoardCategory>,
    pub when: Option<GalleryWhenFilter>,
    pub agent_id: Option<String>,
    pub query: String,
    pub sort: GallerySort,
    pub list_column: ListColumn,
    pub list_ascending: bool,
}
