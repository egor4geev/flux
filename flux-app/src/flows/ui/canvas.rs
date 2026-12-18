//! Full-bleed interactive GPUI node canvas for Automations (ADR-045, Part 3a).
//!
//! Layers (bottom to top):
//! 1. Ambient dot-grid background, dashed semantic zones, and gradient cubic Bezier wires
//!    (`PathBuilder::cubic_bezier_to` + `window.paint_path(..., linear_gradient(...))`), plus a
//!    30 fps animated signal pulse strictly while a run is actively executing (0 idle frames).
//! 2. Semantic zone header labels and wire midpoint pills.
//! 3. Frustum-culled semantic node cards (Trigger, Guard, Limits & Country, Agent, Approval,
//!    Plugin Action, Flux Op) with synced input/output port dots, embedded 5h quota bars, live
//!    country pause banners, and Agent live activity strip with "Chat ↗".

/// The structs, one per file.
mod structs {
    pub(super) mod agent_live_strip_info;
    pub(super) mod painted_wire;
    pub(super) mod painted_zone;
    pub(super) mod temp_painted_wire;
}
/// Methods, trait implementations and free functions.
mod implementations {
    pub(super) mod badges;
    mod flows_view;
    pub(super) mod palette;
    pub(super) mod scene;
}

use implementations::badges::{format_timer_chip_label, node_chip, render_trace_pill};
use implementations::palette::port_tone_color;
pub(in crate::flows::ui) use implementations::palette::{
    canvas_bg, mix_opaque, node_category_label, node_source_label, zone_tone_color,
};
pub(in crate::flows) use implementations::palette::{node_accent_color, node_icon_name};
use implementations::scene::paint_canvas_scene;
use structs::agent_live_strip_info::AgentLiveStripInfo;
use structs::painted_wire::PaintedWire;
pub(in crate::flows::ui) use structs::painted_zone::PaintedZone;
use structs::temp_painted_wire::TempPaintedWire;
