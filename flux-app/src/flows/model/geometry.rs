//! Pure geometric primitives for the Automations visual node canvas (ADR-045, Part 3a).
//!
//! Keeps pan/zoom transforms, viewport fitting, port anchor coordinates, cubic Bezier wire
//! evaluation, and two-stage wire hit-testing (AABB reject → curve distance) independent of GPUI
//! rendering so every edge case and the 50-node performance budget are unit-tested directly.

/// The enums, one per file.
mod enums {
    pub(super) mod connect_reject;
    pub(super) mod port_tone;
}
/// The structs, one per file.
mod structs {
    pub(super) mod canvas_camera;
    pub(super) mod output_port_spec;
    pub(super) mod point;
    pub(super) mod rect;
    pub(super) mod viewport_insets;
    pub(super) mod wire_cubic;
}
/// Methods, trait implementations and free functions.
mod implementations {
    pub(super) mod canvas_camera;
    pub(super) mod graph;
    pub(super) mod layout;
    mod point;
    pub(super) mod ports;
    mod rect;
    mod wire_cubic;
}

pub(crate) use enums::connect_reject::ConnectReject;
pub(crate) use enums::port_tone::PortTone;
pub(crate) use implementations::canvas_camera::*;
pub(crate) use implementations::graph::*;
pub(crate) use implementations::layout::auto_layout_flow;
pub(crate) use implementations::ports::{
    NODE_WIDTH, PORT_BOTTOM_PAD, PORT_IN_Y, PORT_RADIUS, PORT_ROW_GAP, PORT_ROW_H, PORT_TOP_PAD,
    estimate_node_height, flow_content_bounds, input_port_world, node_output_ports,
    output_port_world, resolved_node_height,
};
pub(crate) use structs::canvas_camera::CanvasCamera;
pub(crate) use structs::output_port_spec::OutputPortSpec;
pub(crate) use structs::point::Pt;
pub(crate) use structs::rect::Rect;
pub(crate) use structs::viewport_insets::ViewportInsets;
pub(crate) use structs::wire_cubic::WireCubic;
