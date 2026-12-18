use flux_agent::EntryId;

/// A text of Claude's to parse.
pub(in crate::agents::ui::transcript) struct TextJob {
    pub(in crate::agents::ui::transcript) id: EntryId,
    pub(in crate::agents::ui::transcript) text: String,
    pub(in crate::agents::ui::transcript) streaming: bool,
}
