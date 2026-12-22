//! The conversation of a Claude chat, in the "chat" look the author chose for part 10.2: the
//! user's messages are bubbles on the right (mentions at their ends as chips above, pictures as
//! thumbnails, the time under them), Claude's turns are on the left under its avatar — Markdown,
//! the minor steps (reads, searches, thinking, task updates) folded into a group, the major ones
//! as cards (a command, an edit, a subagent) — and a turn that changed files ends with the "Done"
//! card. `!` commands are terminal cards on the user's side; notices and the line of what Claude
//! is doing now complete it.
//!
//! The conversation is a gpui `list` anchored to the bottom, as a chat log: it follows new content
//! while the user is at the end and stays put when they scrolled up (a "↓" button brings them
//! back). Its items ([`Item`](crate::model::transcript::Item)) are the shown entries, minor steps in a row being one item; only the
//! visible items are drawn, and an item whose content changed is measured again
//! (`TranscriptState::sync` compares a fingerprint of each). Claude's Markdown is parsed once per
//! change of the text and highlighted off the UI thread when the text is complete.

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
    pub(super) mod parsed;
    pub(super) mod picture_job;
    pub(super) mod renderer;
    pub(super) mod text_job;
    pub(super) mod transcript_state;
}
/// Methods, trait implementations and free functions.
mod implementations {
    pub(super) mod activity;
    pub(super) mod attachments;
    pub(super) mod classification;
    pub(super) mod controls;
    mod decoded_thumb;
    mod fold;
    mod glide;
    mod mailbox;
    pub(super) mod message_list;
    pub(super) mod notices;
    pub(super) mod registration;
    pub(super) mod renderer;
    pub(super) mod scrolling;
    pub(super) mod text_cache;
    pub(super) mod thumbnails;
    pub(super) mod transcript_state;
    pub(super) mod turn_labels;
}

use enums::decoded_thumb::DecodedThumb;
use enums::glide_to::GlideTo;
use enums::redraw::Redraw;
use implementations::activity::AVATAR_GAP;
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
use implementations::controls::counts_label;
use implementations::controls::group_header;
use implementations::controls::note_copied;
use implementations::controls::pulse;
use implementations::controls::small_button;
use implementations::controls::small_button_frame;
use implementations::controls::state_mark;
use implementations::controls::tile;
use implementations::controls::tool_color;
pub use implementations::message_list::COLUMN_INSET;
pub use implementations::message_list::COLUMN_MAX_WIDTH;
pub use implementations::message_list::column;
pub use implementations::message_list::render;
use implementations::notices::NoticeAction;
use implementations::notices::callout;
use implementations::notices::callout_box;
use implementations::notices::note;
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
use structs::fold::Fold;
use structs::glide::Glide;
use structs::live_block::LiveBlock;
use structs::parsed::Parsed;
use structs::picture_job::PictureJob;
use structs::renderer::Renderer;
use structs::text_job::TextJob;
pub use structs::transcript_state::TranscriptState;
