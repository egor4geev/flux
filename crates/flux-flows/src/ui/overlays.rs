//! The islands around the canvas and what floats over it.
//!
//! - The left island: the flows, or the blocks to drag onto the canvas, over the agents' limits.
//! - The header of the middle one, the dock over the canvas' lower edge, the list of blocks.
//! - Over the canvas: what stops the flows, the issues of the open one, a draft to approve.
//! - The bottom island, the Pulse: the last runs with their steps, the drafts, the queue.
//! - In the right one, the builder's chat or the conversation of an agent's step.

/// Methods, trait implementations and free functions.
mod implementations {
    mod approvals;
    mod blocks_list;
    pub(super) mod builder_panel;
    mod dock;
    mod flow_list;
    mod header;
    mod left_panel;
    mod limits;
    mod over_canvas;
    pub(super) mod panels;
    mod picker;
    pub(super) mod previews;
    mod pulse;
    mod queue;
    mod runs;
}

pub(in crate::ui) use implementations::builder_panel::right_head;
pub(in crate::ui) use implementations::panels::floating_bar;
use implementations::previews::{
    flow_source_tags, relative_time_label, selected_flow_reserves, truncate_preview,
};
