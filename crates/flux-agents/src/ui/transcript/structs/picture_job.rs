use flux_agent::EntryId;

pub(in crate::ui::transcript) struct PictureJob {
    pub(in crate::ui::transcript) key: (EntryId, usize),
    pub(in crate::ui::transcript) media_type: String,
    /// Read from the picture cache in the background (`picture_store`).
    pub(in crate::ui::transcript) data: flux_agent::ImageBytes,
    pub(in crate::ui::transcript) max_side: u32,
}
