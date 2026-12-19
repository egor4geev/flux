//! Floating (Islands) and flush-docked (Flat) overlays around the Automations canvas (Part 3a):
//! - Left panel `[Automations | Blocks]` with 5-hour agent quota bars and collapse-to-pill.
//! - Top-right HUD (compact quotas when menu is collapsed, flow switch, Dry Run, Stop All).
//! - Grounded bottom Pulse ("Пульт"): 2-column split on wide viewports (Runs with path highlight
//!   + Approvals / Queue & Digest), 3-tab single column on narrow/high-DPI viewports.
//! - Floating bottom dock (`-`, `100%`, `+`, `Fit`, `Pulse ▾/▴`) gliding above Pulse.
//! - Floating approval toast when Pulse is collapsed and an approval is awaiting decision.

/// Methods, trait implementations and free functions.
mod implementations {
    mod flows_view;
    pub(super) mod panels;
    pub(super) mod previews;
}

pub(in crate::flows::ui) use implementations::panels::{floating_bar, overlay_panel};
use implementations::previews::{
    flow_source_tags, relative_time_label, selected_flow_reserves, truncate_preview,
};
