//! Conversation rows, grouping, labels, message parsing and thumbnail decoding.

/// Enums, one per file.
mod enums {
    pub(super) mod background_run;
    pub(super) mod fold_key;
    pub(super) mod item;
    pub(super) mod kin;
    pub(super) mod line_kind;
    pub(super) mod message_tone;
    pub(super) mod segment;
    pub(super) mod step_row;
}
/// Structs, one per file.
mod structs {
    pub(super) mod action_summary;
    pub(super) mod attachment_block;
    pub(super) mod mention;
    pub(super) mod open;
    pub(super) mod open_markup;
    pub(super) mod patch_line;
    pub(super) mod tool_summary;
    pub(super) mod typed_point;
    pub(super) mod typed_text;
}
/// Traits, one per file.
mod traits {
    pub(super) mod call_path;
}
/// Methods, trait implementations and free functions.
mod implementations {
    pub(super) mod action_summary;
    pub(super) mod activity;
    pub(super) mod attachments;
    pub(super) mod classification;
    pub(super) mod command_results;
    pub(super) mod failures;
    pub(super) mod foreign_text;
    pub(super) mod formatting;
    pub(super) mod grouping;
    mod item;
    pub(super) mod mail_fold;
    pub(super) mod mentions;
    pub(super) mod message_list;
    pub(super) mod message_tone;
    pub(super) mod patches;
    pub(super) mod run_steps;
    pub(super) mod segments;
    pub(super) mod step_rows;
    pub(super) mod step_titles;
    pub(super) mod subagents;
    pub(super) mod thumbnails;
    pub(super) mod timestamps;
    mod tool_entry;
    pub(super) mod tool_labels;
    pub(super) mod turn_labels;
    pub(super) mod typable;
    pub(super) mod typed_blocks;
    mod typed_text;
}

pub(crate) use enums::background_run::BackgroundRun;
pub(crate) use enums::fold_key::FoldKey;
pub(crate) use enums::item::Item;
pub(crate) use enums::line_kind::LineKind;
pub(crate) use enums::message_tone::MessageTone;
pub(crate) use enums::segment::Segment;
pub(crate) use enums::step_row::StepRow;
pub(crate) use implementations::action_summary::action_status;
pub(crate) use implementations::activity::activity_label;
pub(crate) use implementations::attachments::bubble_text;
pub(crate) use implementations::attachments::leading_attachments;
pub(crate) use implementations::classification::command_output;
pub(crate) use implementations::classification::is_minor;
pub(crate) use implementations::classification::leads_turn;
pub(crate) use implementations::classification::shell_command_chain;
pub(crate) use implementations::classification::top_gap;
pub(crate) use implementations::command_results::background_run;
pub(crate) use implementations::command_results::bash_body_texts;
pub(crate) use implementations::command_results::exit_code;
pub(crate) use implementations::command_results::group_summary;
pub(crate) use implementations::failures::lost_connection;
pub(crate) use implementations::foreign_text::why_blocked;
pub(crate) use implementations::formatting::clip_chars;
pub(crate) use implementations::formatting::clip_lines;
use implementations::formatting::compact_json;
pub(crate) use implementations::formatting::first_line;
use implementations::formatting::first_lines;
pub use implementations::formatting::format_duration;
pub(crate) use implementations::formatting::format_elapsed;
pub(crate) use implementations::formatting::format_tokens;
pub(crate) use implementations::formatting::host;
use implementations::formatting::plain_text;
pub(crate) use implementations::formatting::relative;
pub(crate) use implementations::formatting::thinking_label;
pub(crate) use implementations::grouping::find_tool;
pub(crate) use implementations::grouping::find_user;
pub(crate) use implementations::grouping::item_index;
pub(crate) use implementations::grouping::items;
pub(crate) use implementations::grouping::plugin_of;
pub(crate) use implementations::grouping::scope_entries;
pub(crate) use implementations::mail_fold::{
    MAIL_LINE_HEIGHT, MAIL_PREVIEW_LINES, collapsed_height_for_text_boxes,
    mail_likely_exceeds_preview_lines,
};
pub(crate) use implementations::mentions::edge_mentions;
pub(crate) use implementations::message_list::image_format;
pub(crate) use implementations::message_list::is_hidden;
pub(crate) use implementations::message_tone::{
    classify_user_message, message_label_color, message_surface_colors,
};
use implementations::patches::first_changed_line;
pub(crate) use implementations::patches::patch_counts;
pub(crate) use implementations::patches::patch_lines;
pub(crate) use implementations::run_steps::{
    blocked_by, config_of, last_run_step, run_tool, running_phrase, wanted, wanted_name,
    was_declined,
};
pub(crate) use implementations::segments::{bubble_shown, message_segments, split_mentions};
pub(crate) use implementations::step_rows::{chat_items, is_step, step_rows};
pub(crate) use implementations::step_titles::step_title;
pub(crate) use implementations::subagents::agent_answer;
pub(crate) use implementations::subagents::agent_card_answer;
pub(crate) use implementations::subagents::agent_is_running;
pub(crate) use implementations::subagents::agent_progress;
pub(crate) use implementations::subagents::agent_running;
pub(crate) use implementations::subagents::agent_totals;
pub(crate) use implementations::subagents::agent_totals_label;
pub(crate) use implementations::thumbnails::decode_thumbnail;
pub(crate) use implementations::thumbnails::preview_dimensions;
pub(crate) use implementations::thumbnails::tool_image_filename;
pub(crate) use implementations::timestamps::time_label;
pub(crate) use implementations::tool_labels::plugin_group_title;
pub(crate) use implementations::tool_labels::plugin_icon;
pub(crate) use implementations::tool_labels::plugin_summary;
pub(crate) use implementations::tool_labels::tool_display_name;
pub(crate) use implementations::tool_labels::tool_summary;
pub(crate) use implementations::turn_labels::stopped;
pub(crate) use implementations::turn_labels::turn_cost;
pub(crate) use implementations::turn_labels::turn_label;
pub(crate) use implementations::typable::typable;
pub(crate) use implementations::typed_blocks::{
    block_text, blocks_extent, point_at_letters, type_on, typed_end, typed_letters, typed_place,
};
#[cfg(test)]
pub(crate) use implementations::typed_blocks::{shown_text, typed_blocks};
pub(crate) use structs::action_summary::ActionSummary;
pub(crate) use structs::attachment_block::AttachmentBlock;
pub(crate) use structs::mention::Mention;
use structs::open::Open;
use structs::open_markup::OpenMarkup;
pub(crate) use structs::patch_line::PatchLine;
pub(crate) use structs::tool_summary::ToolSummary;
pub(crate) use structs::typed_point::TypedPoint;
pub(crate) use structs::typed_text::TypedText;
pub(crate) use traits::call_path::CallPath;
