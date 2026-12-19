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
pub(in crate::plugins) use enums::mark::Mark;
pub(in crate::plugins) use implementations::attachments::{message_text, offers};
pub(in crate::plugins) use implementations::formatting::{format_marks, link_marks};
pub(in crate::plugins) use implementations::layout::{
    code_parts, code_parts_changed, insertion_index, layout_same, position, row_flags, sticker_only,
};
pub(in crate::plugins) use implementations::links::{is_web_link, record_ranges, shown_addresses};
pub(in crate::plugins) use implementations::message_labels::{
    day_label, message_clock, short_count,
};
pub(in crate::plugins) use implementations::message_style::{is_picture, styling};
pub(in crate::plugins) use implementations::pictures::fit;
pub(in crate::plugins) use implementations::selection::{
    quote, select_key, selectable_texts, stretch,
};
pub(in crate::plugins) use implementations::time_and_size::{
    civil_date, file_size, local_seconds, unix_now,
};
use structs::field_edit::FieldEdit;
pub(in crate::plugins) use structs::transcript_overlay::TranscriptOverlay;
