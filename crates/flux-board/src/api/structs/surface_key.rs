/// Unique identity of one live board revision across all chat tabs in a window.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct SurfaceKey {
    pub session_id: String,
    pub board_id: String,
    pub revision: u64,
}
