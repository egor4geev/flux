/// Presentation mode of the gallery: justified card wall or sortable table list.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum GalleryViewMode {
    #[default]
    Wall,
    List,
}
