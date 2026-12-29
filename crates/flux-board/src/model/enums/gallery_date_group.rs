/// Date section bucket shown in the gallery wall when sorted by newest first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum GalleryDateGroup {
    Today,
    ThisWeek,
    EarlierInMonth { year: i64, month: u32 },
    Month { year: i64, month: u32 },
}
