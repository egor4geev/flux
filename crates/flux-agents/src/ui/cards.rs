//! What a Claude chat asks the user, between the conversation and the message field, in one look
//! ([`crate::ui::blocks`]): permissions and edits (Allow, "Always allow …", Deny, the rare answers
//! behind "…"), the agent's questions one at a time (AskUserQuestion), the plan of plan mode
//! (Approve, Approve and accept edits, Change the plan…); below them, the agent's task list and the
//! background tasks.
//!
//! The cards are stacked oldest first; the newest has the keyboard: the number keys take an answer
//! in its order, ⌘↵ the recommended one (always in accent), the arrows and ↵ any other, Esc denies
//! (keeps planning); space ticks an answer of a question with several. An answer in the user's own
//! words is written in the message field ([`crate::api::ComposerEvent`]), so a letter typed on the
//! buttons goes there too.
//!
//! A card never answers by accident: for a moment after it appears or its question changes it
//! ignores picks ([`SETTLE`](crate::model::cards::settled)), and the click that brings an inactive window forward only does that.
//!
//! A plugin's card (API 0.5, `tools.confirm` of a `write` tool) is one of the session's questions
//! too, drawn as the plugin says: what will be done, its quote, the plugin's buttons — ↵ confirms,
//! Esc rejects.

/// Structs, one per file.
mod structs {
    pub(super) mod cards_state;
}
/// Methods, trait implementations and free functions.
mod implementations {
    mod agent_chat;
    pub(super) mod answers;
    pub(super) mod bindings;
    pub(super) mod buttons;
    pub(super) mod details;
    pub(super) mod interaction;
    pub(super) mod preview;
    pub(super) mod questions;
    pub(super) mod selection;
    pub(super) mod tasks;
}

pub(crate) use crate::actions::PickRow;
use implementations::answers::{
    change_answer, confirm, dismiss, move_highlight, next_question, pending_of, reply_to_question,
    send_answer, take_recommended, take_row, write_answer,
};
pub use implementations::bindings::init;
pub(crate) use implementations::bindings::{
    Confirm, Dismiss, SelectNext, SelectPrevious, TakeRecommended, Toggle,
};
pub(crate) use implementations::buttons::{answer_key, ringed};
use implementations::buttons::{answer_keys, render_buttons};
use implementations::details::NOTE_MAX_HEIGHT;
use implementations::details::render_header;
use implementations::details::render_tool_details;
pub use implementations::interaction::has_focus;
pub use implementations::interaction::render;
pub use implementations::interaction::take_focus;
use implementations::interaction::takes_picks;
use implementations::interaction::type_into_message;
use implementations::preview::render_edit_preview;
use implementations::preview::render_plan;
pub(crate) use implementations::questions::{
    answer_pending_option, question_step, recommended_badge, strip_highlight, strip_keys,
    write_pending_answer,
};
use implementations::questions::{
    render_answered, render_hints, render_options, render_question_footer, render_question_text,
    render_strip,
};
use implementations::selection::PREVIEW_MAX_HEIGHT;
use implementations::selection::ROWS_CONTEXT;
use implementations::selection::render_card;
use implementations::selection::render_plugin_card;
use implementations::tasks::render_background;
use implementations::tasks::render_tasks;
pub use structs::cards_state::CardsState;
