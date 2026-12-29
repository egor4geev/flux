/// Cache key for a decoded board snapshot image (distinguishes light/dark theme and resolution).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(in crate::ui::gallery) struct SnapshotCacheKey {
    pub snapshot_key: String,
    pub dark_theme: bool,
    pub high_res: bool,
}
