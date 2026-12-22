use flux_agent::EntryId;

/// A text of Claude's to parse.
pub(in crate::ui::transcript) struct TextJob {
    pub(in crate::ui::transcript) id: EntryId,
    pub(in crate::ui::transcript) text: String,
    pub(in crate::ui::transcript) streaming: bool,
}
