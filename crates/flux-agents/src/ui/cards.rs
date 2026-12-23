//! What a Claude chat asks the user, above the message field — as the prompts of the CLI, in
//! Flux's design: permission cards (Allow / "Allow and don't ask again for …" / Deny with what to do
//! instead), edits (Accept / Open Diff / Reject), Claude's questions with options (AskUserQuestion),
//! the plan of plan mode (Approve / Approve and accept edits / Keep planning); below them, Claude's
//! task list and the background tasks.
//!
//! The cards are stacked oldest first; the newest has the keyboard: ↑/↓ and the number keys pick
//! a row, ↵ takes it, Esc denies (keeps planning), ⌘↵ accepts an edit; space ticks an answer of a
//! question with several answers. A text field (what to do instead, "Other") is outside the rows,
//! so typing in it never picks one; a letter typed on the rows goes to the message field.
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
    pub(super) mod details;
    pub(super) mod interaction;
    pub(super) mod preview;
    pub(super) mod questions;
    pub(super) mod selection;
    pub(super) mod tasks;
}

pub(crate) use crate::actions::PickRow;
use implementations::answers::close_field;
use implementations::answers::confirm;
use implementations::answers::dismiss;
use implementations::answers::move_highlight;
use implementations::answers::next_question;
use implementations::answers::pending_of;
use implementations::answers::reply_to_question;
use implementations::answers::send_answer;
use implementations::answers::submit_field;
use implementations::answers::take_row;
pub(crate) use implementations::bindings::CloseField;
pub(crate) use implementations::bindings::Confirm;
pub(crate) use implementations::bindings::Dismiss;
use implementations::bindings::FIELD_CONTEXT;
pub(crate) use implementations::bindings::SelectNext;
pub(crate) use implementations::bindings::SelectPrevious;
pub(crate) use implementations::bindings::SubmitField;
pub(crate) use implementations::bindings::Toggle;
pub use implementations::bindings::init;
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
use implementations::questions::render_field;
use implementations::questions::render_question_footer;
use implementations::questions::render_question_options;
use implementations::questions::render_question_text;
use implementations::questions::render_rows;
use implementations::selection::PREVIEW_MAX_HEIGHT;
use implementations::selection::ROWS_CONTEXT;
use implementations::selection::render_card;
use implementations::selection::render_plugin_card;
use implementations::tasks::render_background;
use implementations::tasks::render_tasks;
pub use structs::cards_state::CardsState;
