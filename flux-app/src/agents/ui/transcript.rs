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
//! back). Its items ([`Item`]) are the shown entries, minor steps in a row being one item; only the
//! visible items are drawn, and an item whose content changed is measured again
//! (`TranscriptState::sync` compares a fingerprint of each). Claude's Markdown is parsed once per
//! change of the text and highlighted off the UI thread when the text is complete.

/// Enums, one per file.
mod enums {
    pub(super) mod background_run;
    pub(super) mod decoded_thumb;
    pub(super) mod fold_key;
    pub(super) mod glide_to;
    pub(super) mod item;
    pub(super) mod line_kind;
    pub(super) mod redraw;
    pub(super) mod segment;
}
/// Structs, one per file.
mod structs {
    pub(super) mod attachment_block;
    pub(super) mod fold;
    pub(super) mod glide;
    pub(super) mod live_block;
    pub(super) mod mention;
    pub(super) mod open;
    pub(super) mod parsed;
    pub(super) mod patch_line;
    pub(super) mod picture_job;
    pub(super) mod renderer;
    pub(super) mod text_job;
    pub(super) mod tool_summary;
    pub(super) mod transcript_state;
}
/// Traits, one per file.
mod traits {
    pub(super) mod call_path;
}
/// Methods, trait implementations and free functions.
mod implementations {
    pub(super) mod activity;
    pub(super) mod attachments;
    pub(super) mod classification;
    pub(super) mod command_results;
    pub(super) mod controls;
    mod decoded_thumb;
    mod fold;
    pub(super) mod formatting;
    mod glide;
    pub(super) mod grouping;
    mod item;
    pub(super) mod mentions;
    pub(super) mod message_list;
    pub(super) mod notices;
    pub(super) mod patches;
    pub(super) mod registration;
    pub(super) mod renderer;
    pub(super) mod scrolling;
    pub(super) mod segments;
    pub(super) mod subagents;
    pub(super) mod text_cache;
    pub(super) mod thumbnails;
    pub(super) mod timestamps;
    mod tool_entry;
    pub(super) mod tool_labels;
    pub(super) mod transcript_state;
    pub(super) mod turn_labels;
}

use enums::background_run::BackgroundRun;
use enums::decoded_thumb::DecodedThumb;
use enums::fold_key::FoldKey;
use enums::glide_to::GlideTo;
pub(crate) use enums::item::Item;
pub(crate) use enums::line_kind::LineKind;
use enums::redraw::Redraw;
pub(crate) use enums::segment::Segment;
use implementations::activity::AVATAR_GAP;
use implementations::activity::activity_line;
use implementations::activity::agent_activity_line;
use implementations::activity::agent_task;
use implementations::activity::empty_state;
use implementations::attachments::attachment_preview;
pub(crate) use implementations::attachments::bubble_text;
pub(crate) use implementations::attachments::leading_attachments;
use implementations::classification::command_output;
pub(crate) use implementations::classification::is_minor;
use implementations::classification::item_fingerprint;
use implementations::classification::leads_turn;
use implementations::classification::shell_command_chain;
use implementations::classification::top_gap;
use implementations::command_results::background_run;
pub(crate) use implementations::command_results::bash_body_texts;
use implementations::command_results::exit_code;
pub(crate) use implementations::command_results::group_summary;
use implementations::controls::AVATAR;
use implementations::controls::agent_avatar;
use implementations::controls::avatar;
use implementations::controls::bang_badge;
use implementations::controls::chevron;
use implementations::controls::code_box;
use implementations::controls::copy_icon;
use implementations::controls::counts_label;
use implementations::controls::note_copied;
use implementations::controls::pulse;
use implementations::controls::small_button;
use implementations::controls::small_button_frame;
use implementations::controls::state_mark;
use implementations::controls::tile;
use implementations::controls::tool_color;
use implementations::formatting::clip_chars;
pub(crate) use implementations::formatting::clip_lines;
use implementations::formatting::compact_json;
pub(crate) use implementations::formatting::first_line;
use implementations::formatting::first_lines;
use implementations::formatting::fits_in_row;
pub(crate) use implementations::formatting::format_duration;
pub(crate) use implementations::formatting::format_elapsed;
pub(crate) use implementations::formatting::format_tokens;
use implementations::formatting::host;
use implementations::formatting::plain_text;
pub(crate) use implementations::formatting::relative;
use implementations::formatting::thinking_label;
pub(crate) use implementations::grouping::find_tool;
pub(crate) use implementations::grouping::find_user;
use implementations::grouping::item_index;
pub(crate) use implementations::grouping::items;
use implementations::grouping::plugin_of;
pub(crate) use implementations::grouping::scope_entries;
pub(crate) use implementations::mentions::edge_mentions;
pub use implementations::message_list::COLUMN_INSET;
pub use implementations::message_list::COLUMN_MAX_WIDTH;
pub use implementations::message_list::column;
use implementations::message_list::expand_all;
pub(crate) use implementations::message_list::image_format;
use implementations::message_list::is_hidden;
pub use implementations::message_list::render;
use implementations::notices::NoticeAction;
use implementations::notices::callout;
use implementations::notices::callout_box;
use implementations::notices::note;
use implementations::notices::notice_row;
use implementations::notices::separator;
use implementations::patches::first_changed_line;
pub(crate) use implementations::patches::patch_counts;
pub(crate) use implementations::patches::patch_lines;
pub use implementations::registration::init;
use implementations::renderer::CARD_RADIUS;
use implementations::renderer::CLIP_LINES;
use implementations::renderer::ROW_HEIGHT;
use implementations::scrolling::request_tick;
pub use implementations::scrolling::sync;
pub(crate) use implementations::segments::split_mentions;
use implementations::subagents::agent_answer;
pub(crate) use implementations::subagents::agent_card_answer;
pub(crate) use implementations::subagents::agent_is_running;
use implementations::subagents::agent_progress;
use implementations::subagents::agent_running;
use implementations::subagents::agent_totals;
pub(crate) use implementations::subagents::agent_totals_label;
use implementations::text_cache::collect_texts;
use implementations::text_cache::hash_entry;
use implementations::thumbnails::hash_thumb_states;
use implementations::thumbnails::preview_dimensions;
use implementations::thumbnails::start_pictures;
pub(crate) use implementations::thumbnails::*;
use implementations::timestamps::time_label;
use implementations::tool_labels::plugin_icon;
use implementations::tool_labels::plugin_summary;
use implementations::tool_labels::tool_display_name;
pub(crate) use implementations::tool_labels::tool_summary;
pub(crate) use implementations::transcript_state::REVEALED_FADE;
pub(crate) use implementations::transcript_state::REVEALED_HOLD;
use implementations::turn_labels::stopped;
use implementations::turn_labels::turn_cost;
use implementations::turn_labels::turn_label;
use implementations::turn_labels::turn_mark;
pub(crate) use structs::attachment_block::AttachmentBlock;
use structs::fold::Fold;
use structs::glide::Glide;
use structs::live_block::LiveBlock;
pub(crate) use structs::mention::Mention;
use structs::open::Open;
use structs::parsed::Parsed;
pub(crate) use structs::patch_line::PatchLine;
use structs::picture_job::PictureJob;
use structs::renderer::Renderer;
use structs::text_job::TextJob;
pub(crate) use structs::tool_summary::ToolSummary;
pub use structs::transcript_state::TranscriptState;
use traits::call_path::CallPath;
