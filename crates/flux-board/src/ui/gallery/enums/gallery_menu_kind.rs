/// Which dropdown menu is currently open inside [`BoardGallery`](crate::ui::gallery::BoardGallery).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(in crate::ui::gallery) enum GalleryMenuKind {
    Project,
    Category,
    When,
    Agent,
    Sort,
    ViewerAsk,
    ViewerMore,
}
