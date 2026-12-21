//! Conversation rows, grouping, labels, message parsing and thumbnail decoding.

/// Enums, one per file.
mod enums {
    pub(super) mod background_run;
    pub(super) mod fold_key;
    pub(super) mod item;
    pub(super) mod line_kind;
    pub(super) mod segment;
}
/// Structs, one per file.
mod structs {
    pub(super) mod attachment_block;
    pub(super) mod mention;
    pub(super) mod open;
    pub(super) mod patch_line;
    pub(super) mod tool_summary;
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
    pub(super) mod formatting;
    pub(super) mod grouping;
    mod item;
    pub(super) mod mentions;
    pub(super) mod message_list;
    pub(super) mod patches;
    pub(super) mod segments;
    pub(super) mod subagents;
    pub(super) mod thumbnails;
    pub(super) mod timestamps;
    mod tool_entry;
    pub(super) mod tool_labels;
    pub(super) mod turn_labels;
}

pub(in crate::agents) use enums::background_run::BackgroundRun;
pub(in crate::agents) use enums::fold_key::FoldKey;
pub(crate) use enums::item::Item;
pub(in crate::agents) use enums::line_kind::LineKind;
pub(in crate::agents) use enums::segment::Segment;
pub(in crate::agents) use implementations::activity::activity_label;
pub(crate) use implementations::attachments::bubble_text;
pub(in crate::agents) use implementations::attachments::leading_attachments;
pub(in crate::agents) use implementations::classification::command_output;
pub(crate) use implementations::classification::is_minor;
pub(in crate::agents) use implementations::classification::leads_turn;
pub(in crate::agents) use implementations::classification::shell_command_chain;
pub(in crate::agents) use implementations::classification::top_gap;
pub(in crate::agents) use implementations::command_results::background_run;
pub(crate) use implementations::command_results::bash_body_texts;
pub(in crate::agents) use implementations::command_results::exit_code;
pub(crate) use implementations::command_results::group_summary;
pub(in crate::agents) use implementations::formatting::clip_chars;
pub(in crate::agents) use implementations::formatting::clip_lines;
use implementations::formatting::compact_json;
pub(crate) use implementations::formatting::first_line;
use implementations::formatting::first_lines;
pub(in crate::agents) use implementations::formatting::fits_in_row;
pub(crate) use implementations::formatting::format_duration;
pub(in crate::agents) use implementations::formatting::format_elapsed;
pub(in crate::agents) use implementations::formatting::format_tokens;
pub(in crate::agents) use implementations::formatting::host;
use implementations::formatting::plain_text;
pub(in crate::agents) use implementations::formatting::relative;
pub(in crate::agents) use implementations::formatting::thinking_label;
pub(in crate::agents) use implementations::grouping::chat_items;
pub(crate) use implementations::grouping::find_tool;
pub(crate) use implementations::grouping::find_user;
pub(in crate::agents) use implementations::grouping::item_index;
pub(crate) use implementations::grouping::items;
pub(in crate::agents) use implementations::grouping::plugin_of;
pub(crate) use implementations::grouping::scope_entries;
pub(in crate::agents) use implementations::mentions::edge_mentions;
pub(crate) use implementations::message_list::image_format;
pub(in crate::agents) use implementations::message_list::is_hidden;
use implementations::patches::first_changed_line;
pub(in crate::agents) use implementations::patches::patch_counts;
pub(in crate::agents) use implementations::patches::patch_lines;
pub(in crate::agents) use implementations::segments::split_mentions;
pub(in crate::agents) use implementations::subagents::agent_answer;
pub(crate) use implementations::subagents::agent_card_answer;
pub(crate) use implementations::subagents::agent_is_running;
pub(in crate::agents) use implementations::subagents::agent_progress;
pub(in crate::agents) use implementations::subagents::agent_running;
pub(in crate::agents) use implementations::subagents::agent_totals;
pub(crate) use implementations::subagents::agent_totals_label;
pub(in crate::agents) use implementations::thumbnails::decode_thumbnail;
pub(in crate::agents) use implementations::thumbnails::preview_dimensions;
pub(crate) use implementations::thumbnails::tool_image_filename;
pub(in crate::agents) use implementations::timestamps::time_label;
pub(in crate::agents) use implementations::tool_labels::plugin_group_title;
pub(in crate::agents) use implementations::tool_labels::plugin_icon;
pub(in crate::agents) use implementations::tool_labels::plugin_summary;
pub(in crate::agents) use implementations::tool_labels::tool_display_name;
pub(crate) use implementations::tool_labels::tool_summary;
pub(in crate::agents) use implementations::turn_labels::stopped;
pub(in crate::agents) use implementations::turn_labels::turn_cost;
pub(in crate::agents) use implementations::turn_labels::turn_label;
pub(in crate::agents) use structs::attachment_block::AttachmentBlock;
pub(in crate::agents) use structs::mention::Mention;
use structs::open::Open;
pub(in crate::agents) use structs::patch_line::PatchLine;
pub(crate) use structs::tool_summary::ToolSummary;
pub(in crate::agents) use traits::call_path::CallPath;
