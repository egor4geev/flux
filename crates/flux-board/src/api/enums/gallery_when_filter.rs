/// Time window filter applied to a board's save timestamp.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum GalleryWhenFilter {
    Today,
    Week,
    Month,
    Older,
}
