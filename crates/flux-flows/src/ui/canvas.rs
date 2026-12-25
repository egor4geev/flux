//! The canvas of the Automations window: the open flow as blocks joined by wires.
//!
//! From the bottom up: the grid, the groups and the wires (painted by one `canvas` element,
//! `CanvasScene`), the groups' titles and the wires' labels, the blocks near the visible part, the
//! two buttons of the wire under the pointer. Nothing is redrawn at rest; the dashes of a wire move
//! only while a run goes.

/// The structs, one per file.
mod structs {
    pub(super) mod agent_live_strip_info;
    pub(super) mod canvas_scene;
    pub(super) mod drawn_wire;
    pub(super) mod node_chip;
    pub(super) mod painted_wire;
    pub(super) mod painted_zone;
    pub(super) mod placed_node;
}
/// Methods, trait implementations and free functions.
mod implementations {
    pub(super) mod badges;
    pub(super) mod canvas_scene;
    mod interactions;
    pub(super) mod node_card;
    mod node_chip;
    pub(super) mod node_chips;
    mod node_extras;
    mod node_ports;
    pub(super) mod palette;
    pub(super) mod stage;
    mod wire_pills;
}

use implementations::badges::render_trace_pill;
use implementations::canvas_scene::dots_color;
pub(in crate::ui) use implementations::palette::{
    canvas_bg, mix_opaque, node_kind_line, node_tile, zone_tone_color,
};
use implementations::palette::{card_bg, port_tone_color};
pub(crate) use implementations::palette::{node_accent_color, node_icon_name};
use implementations::{node_card, node_chips, stage};
use structs::agent_live_strip_info::AgentLiveStripInfo;
use structs::canvas_scene::CanvasScene;
use structs::drawn_wire::DrawnWire;
use structs::node_chip::NodeChip;
use structs::painted_wire::PaintedWire;
pub(in crate::ui) use structs::painted_zone::PaintedZone;
use structs::placed_node::PlacedNode;
