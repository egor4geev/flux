/// Sort order for the gallery wall view.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum GallerySort {
    #[default]
    Newest,
    LeastRecentlyOpened,
    Title,
}
