use crate::api::gallery::{BoardCategory, GallerySort, GalleryWhenFilter};
use crate::model::enums::gallery_project_filter::GalleryProjectFilter;

/// Concrete action triggered by choosing an item from a gallery dropdown menu.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::ui::gallery) enum GalleryMenuAction {
    SetProject(GalleryProjectFilter),
    SetCategory(Option<BoardCategory>),
    SetWhen(Option<GalleryWhenFilter>),
    SetAgent(Option<String>),
    SetSort(GallerySort),
    AskInCurrentChat,
    AskInNewChat,
    SetScope(bool),
    OpenSourceChat,
    DeleteBoard,
}
