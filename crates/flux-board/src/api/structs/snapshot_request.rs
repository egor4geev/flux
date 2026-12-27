/// Key passed to [`BoardSnapshotLoader`](crate::api::gallery::BoardSnapshotLoader) for one
/// visible board thumbnail or preview.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct SnapshotRequest {
    pub board_id: String,
    pub snapshot_key: String,
    pub dark_theme: bool,
}
