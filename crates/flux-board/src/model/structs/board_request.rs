/// A request of the page that waits for its turn, addressed the way the bridge answers it.
pub(in crate::model) struct BoardRequest {
    pub(in crate::model) id: u32,
    pub(in crate::model) address: String,
    pub(in crate::model) site: String,
}
