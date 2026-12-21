//! Feed ordering, grouping, labels, text ranges, field formatting and picture sizes.
mod enums {
    pub(super) mod mark;
}
mod structs {
    pub(super) mod field_edit;
    pub(super) mod transcript_overlay;
}
mod implementations {
    pub(super) mod attachments;
    #[cfg(test)]
    mod fixtures;
    pub(super) mod formatting;
    pub(super) mod layout;
    pub(super) mod links;
    mod mark;
    pub(super) mod message_labels;
    pub(super) mod message_style;
    pub(super) mod pictures;
    pub(super) mod selection;
    pub(super) mod time_and_size;
    mod transcript_overlay;
}
pub(crate) use enums::mark::Mark;
pub(crate) use implementations::attachments::{message_text, offers};
pub(crate) use implementations::formatting::{format_marks, link_marks};
pub(crate) use implementations::layout::{
    code_parts, code_parts_changed, insertion_index, layout_same, position, row_flags, sticker_only,
};
pub(crate) use implementations::links::{is_web_link, record_ranges, shown_addresses};
pub(crate) use implementations::message_labels::{day_label, message_clock, short_count};
pub(crate) use implementations::message_style::{is_picture, styling};
pub(crate) use implementations::pictures::fit;
pub(crate) use implementations::selection::{quote, select_key, selectable_texts, stretch};
pub(crate) use implementations::time_and_size::{civil_date, file_size, local_seconds, unix_now};
use structs::field_edit::FieldEdit;
pub(crate) use structs::transcript_overlay::TranscriptOverlay;
