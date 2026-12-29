/// A pending or active pointer request targeting a selector on a specific board.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BoardPoint {
    pub board_id: String,
    pub selector: String,
}
