//! Console session tree projection, navigation, filters, selection, timestamps and question picks.

/// Enums, one per file.
mod enums {
    pub(super) mod console_row_kind;
    pub(super) mod live_fit;
    pub(super) mod live_look;
    pub(super) mod nav_outcome;
    pub(super) mod press;
    pub(super) mod row_id;
    pub(super) mod section;
}
/// Structs, one per file.
mod structs {
    pub(super) mod aggregate_status;
    pub(super) mod live_strip;
    pub(super) mod picks;
    pub(super) mod press_guard;
    pub(super) mod projected_row;
    pub(super) mod projection;
    pub(super) mod pure_row;
    pub(super) mod pure_tree;
    pub(super) mod quick_question;
    pub(super) mod row_key;
    pub(super) mod row_presses;
    pub(super) mod row_state;
    pub(super) mod session_node;
    pub(super) mod tree_options;
    pub(super) mod tree_projection;
}
/// Methods, trait implementations and free functions.
mod implementations {
    mod aggregate_status;
    pub(super) mod limit_window;
    pub(super) mod live_strip;
    pub(super) mod navigation;
    mod picks;
    mod press_guard;
    pub(super) mod quick_question;
    pub(super) mod row_state;
    pub(super) mod rows;
    pub(super) mod selection;
    pub(super) mod timestamps;
    pub(super) mod tree;
    #[cfg(test)]
    mod tree_tests;
}

pub(crate) use enums::console_row_kind::ConsoleRowKind;
pub(crate) use enums::live_fit::LiveFit;
pub(crate) use enums::live_look::LiveLook;
pub(crate) use enums::nav_outcome::NavOutcome;
pub(crate) use enums::press::Press;
pub(crate) use enums::row_id::RowId;
pub(crate) use enums::section::Section;
pub(crate) use implementations::limit_window::shown_window;
pub(crate) use implementations::live_strip::{SHOWN_STRIPS, by_need, main_action, with_leaving};
pub(crate) use implementations::navigation::{step_left, step_right, step_vertical};
pub(crate) use implementations::quick_question::{
    option_label, quick_question, strip_recommended_markers,
};
pub(crate) use implementations::row_state::permission_subject;
pub(crate) use implementations::rows::{agent_counts, build_console_tree, row_names};
pub(crate) use implementations::selection::{next_selected_for_live_session, session_id};
pub(crate) use implementations::timestamps::{resets_at, seconds, short_when, worked_ago};
use implementations::tree::{RECENT, project_tree};
pub(crate) use implementations::tree::{ROOT_HISTORY, matches_words};
pub(crate) use structs::aggregate_status::AggregateStatus;
pub(crate) use structs::live_strip::LiveStrip;
pub(crate) use structs::picks::Picks;
pub(crate) use structs::press_guard::PressGuard;
pub(crate) use structs::projected_row::ProjectedRow;
use structs::projection::Projection;
use structs::pure_row::PureRow;
use structs::pure_tree::PureTree;
pub(crate) use structs::quick_question::QuickQuestion;
pub(crate) use structs::row_key::RowKey;
pub(crate) use structs::row_presses::RowPresses;
pub(crate) use structs::row_state::RowState;
use structs::session_node::SessionNode;
pub(crate) use structs::tree_options::TreeOptions;
pub(crate) use structs::tree_projection::TreeProjection;
