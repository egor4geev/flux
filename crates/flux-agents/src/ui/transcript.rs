//! The conversation of a chat: the user's messages are gray bubbles on the right (mentions at
//! their ends as chips above, pictures as thumbnails, the time under them), the agent's turns are
//! on the left under its name — Markdown, a timeline of steps (reads, searches, commands,
//! thinking, tasks), cards of edits and subagents, answered questions and plans as quiet lines —
//! and a turn that changed files ends with its summary. `!` commands are terminal cards on the
//! user's side; notices and the line of what the agent is doing now complete it.
//!
//! The conversation is a gpui `list` anchored to the bottom, as a chat log: it follows new content
//! while the user is at the end and stays put when they scrolled up (a "↓" button brings them
//! back). Its items ([`Item`](crate::model::transcript::Item)) are the shown entries, steps in a
//! row being one item; only the visible items are drawn, and an item whose content changed is
//! measured again (`TranscriptState::sync` compares a fingerprint of each). The agent's Markdown is
//! parsed once per change of the text and highlighted off the UI thread when the text is complete.
//!
//! Every item is in a [`column()`] of its own: the one place that limits the conversation's width,
//! and so that an item's height is right whatever is in it. In a row of an item a text keeps one
//! line (`truncate`) or takes the row's rest (`flex_1().min_w_0()`), else it runs out of the
//! column: the narrowest width of a text is its whole line.

/// Enums, one per file.
mod enums {
    pub(super) mod decoded_thumb;
    pub(super) mod glide_to;
    pub(super) mod redraw;
}
/// Structs, one per file.
mod structs {
    pub(super) mod fold;
    pub(super) mod glide;
    pub(super) mod live_block;
    pub(super) mod mail_body;
    pub(super) mod mail_measure;
    pub(super) mod match_line;
    pub(super) mod match_probe;
    pub(super) mod match_seek;
    pub(super) mod parsed;
    pub(super) mod picture_job;
    pub(super) mod renderer;
    pub(super) mod text_job;
    pub(super) mod transcript_state;
    pub(super) mod typed_entry;
    pub(super) mod typing;
}
/// Methods, trait implementations and free functions.
mod implementations {
    pub(super) mod activity;
    mod agent_card;
    mod answered;
    pub(super) mod attachments;
    mod blocked_card;
    pub(super) mod classification;
    pub(super) mod controls;
    mod decoded_thumb;
    pub(super) mod edit_card;
    mod errors;
    mod fold;
    mod glide;
    mod mail_body;
    pub(super) mod mailbox;
    mod match_probe;
    mod match_seek;
    pub(super) mod message_list;
    pub(super) mod notices;
    pub(super) mod registration;
    pub(super) mod renderer;
    pub(super) mod scrolling;
    pub(super) mod text_cache;
    pub(super) mod thumbnails;
    pub(super) mod timeline;
    mod tool_details;
    pub(super) mod transcript_state;
    pub(super) mod turn_labels;
    mod turn_summary;
    mod typed_entry;
    pub(super) mod typing;
    mod typing_controls;
    pub(super) mod typing_keys;
}

use enums::decoded_thumb::DecodedThumb;
use enums::glide_to::GlideTo;
use enums::redraw::Redraw;
use implementations::activity::activity_line;
use implementations::activity::agent_activity_line;
use implementations::activity::agent_task;
use implementations::activity::empty_state;
use implementations::attachments::attachment_preview;
use implementations::classification::item_fingerprint;
use implementations::controls::AVATAR;
use implementations::controls::agent_avatar;
use implementations::controls::avatar;
use implementations::controls::bang_badge;
use implementations::controls::chevron;
use implementations::controls::code_box;
use implementations::controls::copy_icon;
pub(crate) use implementations::controls::counts_label;
use implementations::controls::note_copied;
use implementations::controls::pulse;
use implementations::controls::small_button;
use implementations::controls::small_button_frame;
use implementations::controls::state_mark;
use implementations::controls::tool_color;
pub(crate) use implementations::edit_card::patch_line;
use implementations::mailbox::message_status;
pub use implementations::message_list::COLUMN_INSET;
pub use implementations::message_list::column;
pub use implementations::message_list::column_inset;
pub use implementations::message_list::render;
use implementations::notices::callout_box;
use implementations::notices::note;
use implementations::notices::notice_line;
use implementations::notices::notice_row;
use implementations::notices::separator;
pub use implementations::registration::init;
use implementations::renderer::CARD_RADIUS;
use implementations::renderer::CLIP_LINES;
use implementations::renderer::ROW_HEIGHT;
use implementations::scrolling::request_tick;
pub use implementations::scrolling::sync;
use implementations::text_cache::collect_texts;
use implementations::text_cache::hash_entry;
use implementations::thumbnails::hash_thumb_states;
use implementations::thumbnails::start_pictures;
pub(crate) use implementations::transcript_state::REVEALED_FADE;
pub(crate) use implementations::transcript_state::REVEALED_HOLD;
use implementations::turn_labels::turn_mark;
use implementations::typing::typing_on;
pub(crate) use implementations::typing_keys::typing_actions;
use implementations::typing_keys::{
    ChangeTypingSpeed, PauseTyping, ShowWholeAnswer, TypeAnswerAgain,
};
use structs::fold::Fold;
use structs::glide::Glide;
use structs::live_block::LiveBlock;
use structs::mail_body::MailBody;
use structs::mail_measure::MailMeasure;
use structs::match_line::MatchLine;
use structs::match_probe::MatchProbe;
use structs::match_seek::MatchSeek;
use structs::parsed::Parsed;
use structs::picture_job::PictureJob;
use structs::renderer::Renderer;
use structs::text_job::TextJob;
pub use structs::transcript_state::TranscriptState;
use structs::typed_entry::TypedEntry;
use structs::typing::Typing;
