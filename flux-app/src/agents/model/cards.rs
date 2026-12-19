//! Card answers, row choices, input decisions, edit previews and task labels.

/// Enums, one per file.
mod enums {
    pub(super) mod choice;
    pub(super) mod preview_kind;
}
/// Structs, one per file.
mod structs {
    pub(super) mod card_state;
    pub(super) mod row;
}
/// Methods, trait implementations and free functions.
mod implementations {
    pub(super) mod answers;
    pub(super) mod details;
    pub(super) mod interaction;
    pub(super) mod options;
    pub(super) mod preview;
    pub(super) mod tasks;
}

pub(in crate::agents) use enums::choice::Choice;
pub(in crate::agents) use enums::preview_kind::PreviewKind;
pub(in crate::agents) use implementations::answers::DECLINED;
pub(crate) use implementations::answers::{deny, keep_planning, question_answers};
use implementations::details::compact_preview;
pub(in crate::agents) use implementations::details::tool_title;
pub(crate) use implementations::details::{request_title_for, tool_details};
pub(in crate::agents) use implementations::interaction::{
    activating, highlighted_blocks, new_card, settled, space_toggles, typed_text,
};
pub(crate) use implementations::options::suggestion_label;
pub(in crate::agents) use implementations::options::{rows, short_path};
pub(in crate::agents) use implementations::preview::{line_counts, preview_lines};
pub(in crate::agents) use implementations::tasks::{file_name, reason_text, task_call};
pub(in crate::agents) use structs::card_state::CardState;
pub(in crate::agents) use structs::row::Row;
