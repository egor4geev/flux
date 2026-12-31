//! Card answers, row choices, input decisions, edit previews and task labels.

/// Enums, one per file.
mod enums {
    pub(super) mod choice;
    pub(super) mod preview_kind;
    pub(super) mod reply_kind;
}
/// Structs, one per file.
mod structs {
    pub(super) mod card_state;
    pub(super) mod decision;
    pub(super) mod reply;
    pub(super) mod row;
    pub(super) mod sight;
}
/// Methods, trait implementations and free functions.
mod implementations {
    pub(super) mod answers;
    pub(super) mod decisions;
    pub(super) mod details;
    pub(super) mod in_sight;
    pub(super) mod interaction;
    pub(super) mod open_card;
    pub(super) mod options;
    pub(super) mod picks;
    pub(super) mod preview;
    pub(super) mod replies;
    pub(super) mod run_cards;
    pub(super) mod tasks;
    pub(super) mod visible;
}

pub(crate) use enums::choice::Choice;
pub(crate) use enums::preview_kind::PreviewKind;
pub use enums::reply_kind::ReplyKind;
pub(crate) use implementations::answers::DECLINED;
pub(crate) use implementations::answers::{deny, feedback_of, keep_planning, question_answers};
pub(crate) use implementations::decisions::{decision, declined_run};
use implementations::details::compact_preview;
pub(crate) use implementations::details::{request_title_for, tool_details};
pub(crate) use implementations::in_sight::{beginning, may_allow};
pub(crate) use implementations::interaction::{
    activating, highlighted_blocks, new_card, settled, space_toggles, typed_text,
};
pub(crate) use implementations::open_card::{folded, key_takes};
pub(crate) use implementations::options::suggestion_label;
pub(crate) use implementations::options::{rows, short_path};
pub(crate) use implementations::picks::{first_highlight, recommended_options, recommended_row};
pub(crate) use implementations::preview::{line_counts, preview_lines};
pub(crate) use implementations::replies::{message_answer, reply_to};
pub(crate) use implementations::run_cards::{
    fact_label, grant_words, is_run_card, run_details, run_facts, run_rows, run_stops, run_title,
};
pub(crate) use implementations::tasks::{file_name, reason_text, task_call};
pub(crate) use implementations::visible::{visible, visible_line};
pub(crate) use structs::card_state::CardState;
pub(crate) use structs::decision::Decision;
pub use structs::reply::Reply;
pub(crate) use structs::row::Row;
pub(crate) use structs::sight::Sight;
