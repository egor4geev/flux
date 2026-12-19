use flux_agent::EntryId;

pub(in crate::agents::ui::transcript) struct PictureJob {
    pub(in crate::agents::ui::transcript) key: (EntryId, usize),
    pub(in crate::agents::ui::transcript) media_type: String,
    /// Read from the picture cache in the background (`picture_store`).
    pub(in crate::agents::ui::transcript) data: flux_agent::ImageBytes,
    pub(in crate::agents::ui::transcript) max_side: u32,
}
