use flux_flow::{Edge, Flow, Node, NodeId, NodeKind, Zone};
use gpui::prelude::*;
use gpui::{AnyElement, Context, IntoElement, MouseButton, canvas, div, px};

use crate::service::LiveNodeState;
use crate::ui::canvas::{
    CanvasScene, DrawnWire, PaintedWire, PaintedZone, PlacedNode, canvas_bg, dots_color,
    mix_opaque, port_tone_color, zone_tone_color,
};
use crate::ui::editor::{CanvasInteraction, FlowsView, ResolvedTrace, port_label_for_node};
use crate::ui::groups::zone_title_size;
use crate::view::geometry::{
    NODE_WIDTH, OutputPortSpec, PortTone, Pt, Rect, WireCubic, input_port_world, node_output_ports,
    output_port_world, resolved_node_height,
};
use flux_base::components as ui;
use flux_base::settings::UiStyle;
use flux_base::theme::UiColors;
use flux_base::{agent_registry, motion};

/// The space a group keeps under a block that has grown.
const ZONE_BOTTOM_PAD: f32 = 22.;
/// The wires shorter than this show their label only under the pointer.
const LABEL_ROOM: f32 = 54.;

impl FlowsView {
    /// Returns a node's effective world position, overlaying live drag offsets without disk I/O.
    pub(in crate::ui) fn effective_node_pos(&self, node: &Node) -> Pt {
        let stored = Pt::new(node.position.x, node.position.y);
        match &self.interaction {
            Some(CanvasInteraction::NodeDrag(drag)) => {
                if drag.node_id == node.id {
                    return drag.current_pos;
                }
                if let Some((_, orig)) = drag.companions.iter().find(|(id, _)| id == &node.id) {
                    return Pt::new(
                        orig.x + drag.current_pos.x - drag.orig_pos.x,
                        orig.y + drag.current_pos.y - drag.orig_pos.y,
                    );
                }
                stored
            }
            Some(CanvasInteraction::ZoneDrag(drag)) if drag.members.contains(&node.id) => {
                Pt::new(stored.x + drag.delta.x, stored.y + drag.delta.y)
            }
            _ => stored,
        }
    }

    /// A group's world frame, overlaying a live drag or resize of it.
    fn effective_zone_rect(&self, zone: &Zone) -> Rect {
        match &self.interaction {
            Some(CanvasInteraction::ZoneDrag(drag)) if drag.zone_id == zone.id => Rect::from_xywh(
                zone.x + drag.delta.x,
                zone.y + drag.delta.y,
                zone.width,
                zone.height,
            ),
            Some(CanvasInteraction::ZoneResize(resize)) if resize.zone_id == zone.id => {
                Rect::from_xywh(zone.x, zone.y, resize.size.0, resize.size.1)
            }
            _ => Rect::from_xywh(zone.x, zone.y, zone.width, zone.height),
        }
    }

    /// The canvas: the grid, the groups, the wires, the blocks.
    pub(in crate::ui) fn render_canvas_stage(
        &self,
        flow: Option<&Flow>,
        trace: Option<&ResolvedTrace>,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let nodes = flow.map_or_else(Vec::new, |flow| self.placed_nodes(flow, trace, cx));
        let zones = flow.map_or_else(Vec::new, |flow| self.painted_zones(flow, &nodes, ui));
        let wires = flow.map_or_else(Vec::new, |flow| self.painted_wires(flow, &nodes, trace, ui));
        self.remember_places(&nodes, &wires);

        let scene = CanvasScene {
            camera: self.camera,
            dots: dots_color(ui),
            zones: zones.clone(),
            drawn_wire: flow.and_then(|flow| self.drawn_wire(flow, ui)),
            phase: if motion::enabled() {
                self.pulse_phase
            } else {
                0.
            },
            wires: wires.clone(),
        };
        let zone_titles: Vec<AnyElement> = spread_titles(zones, self.camera.zoom)
            .into_iter()
            .flat_map(|zone| self.render_zone_overlay(zone, ui, cx))
            .collect();
        let (labels, controls) = self.render_wire_pills(wires, ui, cx);
        let issues = flow.map_or_else(Vec::new, |flow| self.flow_issues(flow, cx));
        let cards: Vec<AnyElement> = flow.map_or_else(Vec::new, |flow| {
            nodes
                .iter()
                .filter(|placed| placed.visible)
                .map(|placed| {
                    let issue = issues
                        .iter()
                        .find(|issue| issue.node.as_ref() == Some(&placed.node.id));
                    self.render_node_card(flow, placed, trace, issue, ui, cx)
                })
                .collect()
        });
        self.canvas_surface(scene, ui, cx)
            .children(zone_titles)
            .children(labels)
            .children(cards)
            // Over the blocks: a neighbour never covers the buttons of a wire.
            .children(controls)
            .children(self.marquee_frame(ui))
    }

    /// The canvas' own element: it paints the scene and takes the gestures.
    fn canvas_surface(
        &self,
        scene: CanvasScene,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let view = cx.entity_id();
        let bounds_cell = self.viewport_bounds.clone();
        let dropping = matches!(
            &self.interaction,
            Some(CanvasInteraction::CatalogDrag(drag)) if drag.moved
        );
        let corner = match ui::style(cx) {
            UiStyle::Islands => ui::RADIUS_LG - 1.,
            UiStyle::Flat => 0.,
        };
        div()
            .id("flows-canvas-viewport")
            .relative()
            .size_full()
            .overflow_hidden()
            .bg(canvas_bg(ui))
            // The island's own corners: a clip is a rectangle and would leave them square.
            .rounded_b(px(corner))
            .map(|canvas| match &self.interaction {
                Some(CanvasInteraction::Pan(_)) => canvas.cursor_grabbing(),
                Some(CanvasInteraction::WireDraw(_)) => canvas.cursor_crosshair(),
                _ => canvas.cursor_grab(),
            })
            .on_mouse_down(MouseButton::Left, cx.listener(Self::on_canvas_mouse_down))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(Self::on_canvas_right_mouse_down),
            )
            .on_scroll_wheel(cx.listener(Self::on_canvas_wheel))
            .on_pinch(cx.listener(Self::on_canvas_pinch))
            .child(
                canvas(
                    move |bounds, window, _| {
                        if bounds_cell.replace(bounds).size != bounds.size {
                            window.on_next_frame(move |_, cx| cx.notify(view));
                        }
                    },
                    move |bounds, (), window, _| scene.paint(bounds, window),
                )
                .absolute()
                .inset_0()
                .size_full(),
            )
            .when(dropping, |canvas| {
                canvas.child(
                    div()
                        .absolute()
                        .inset_0()
                        .rounded_b(px(corner))
                        .border_2()
                        .border_color(UiColors::tint(ui.accent, 0.45)),
                )
            })
    }

    /// Every block with its place; only those near the canvas are drawn.
    fn placed_nodes<'a>(
        &self,
        flow: &'a Flow,
        trace: Option<&ResolvedTrace>,
        cx: &Context<Self>,
    ) -> Vec<PlacedNode<'a>> {
        let measured = self.measured_heights.borrow();
        let agents = agent_registry::enabled_factories(cx).len().max(1);
        let canvas = self.canvas_rect();
        flow.nodes
            .iter()
            .map(|node| {
                let ports = self.node_ports(flow, node);
                let banner = !measured.contains_key(&node.id)
                    && self.node_has_extra_banner(flow, node, trace, cx);
                let height = resolved_node_height(node, &measured, ports.len(), agents, banner);
                let pos = self.effective_node_pos(node);
                let screen = self
                    .camera
                    .world_rect_to_screen(Rect::from_xywh(pos.x, pos.y, NODE_WIDTH, height));
                PlacedNode {
                    node,
                    pos,
                    height,
                    ports,
                    screen,
                    visible: screen.padded(48.).intersects(canvas),
                }
            })
            .collect()
    }

    /// The block's outputs. An action that nothing follows shows its one only when selected, to
    /// draw a wire from.
    fn node_ports(&self, flow: &Flow, node: &Node) -> Vec<OutputPortSpec> {
        let mut ports = node_output_ports(flow, node);
        if ports.is_empty()
            && let NodeKind::PluginAction(cfg) = &node.kind
            && self.is_node_selected(&node.id)
        {
            ports.push(OutputPortSpec {
                id: cfg.output_port.clone(),
                tone: PortTone::Success,
            });
        }
        ports
    }

    /// The part of the screen worth drawing; before the first layout, a window's worth.
    fn canvas_rect(&self) -> Rect {
        let size = self.viewport_bounds.get().size;
        let side = |measured: gpui::Pixels, usual: f32| {
            if measured > px(1.) {
                f32::from(measured)
            } else {
                usual
            }
        };
        Rect::from_xywh(0., 0., side(size.width, 1600.), side(size.height, 1000.))
    }

    /// The groups near the canvas. One whose block has grown reaches below that block.
    fn painted_zones(&self, flow: &Flow, nodes: &[PlacedNode], ui: UiColors) -> Vec<PaintedZone> {
        let canvas = self.canvas_rect();
        flow.zones
            .iter()
            .filter_map(|zone| {
                let frame = self.effective_zone_rect(zone);
                let inside = |placed: &&PlacedNode| {
                    let pos = placed.pos;
                    pos.x >= frame.min_x - 8.
                        && pos.x + NODE_WIDTH <= frame.max_x + 8.
                        && pos.y >= frame.min_y - 8.
                        && pos.y <= frame.max_y + 8.
                };
                let bottom = nodes
                    .iter()
                    .filter(inside)
                    .map(|placed| placed.pos.y + placed.height + ZONE_BOTTOM_PAD)
                    .fold(frame.max_y, f32::max);
                let world = Rect::from_xywh(
                    frame.min_x,
                    frame.min_y,
                    frame.width(),
                    bottom - frame.min_y,
                );
                let rect = self.camera.world_rect_to_screen(world);
                rect.padded(24.).intersects(canvas).then(|| PaintedZone {
                    id: zone.id.clone(),
                    rect,
                    world,
                    color: zone_tone_color(zone.tone, ui),
                    title: zone.title.clone(),
                    selected: self.selected_zone.as_ref() == Some(&zone.id),
                    title_left: rect.min_x,
                })
            })
            .collect()
    }

    fn painted_wires(
        &self,
        flow: &Flow,
        nodes: &[PlacedNode],
        trace: Option<&ResolvedTrace>,
        ui: UiColors,
    ) -> Vec<PaintedWire> {
        let canvas = self.canvas_rect();
        let places: std::collections::HashMap<&NodeId, &PlacedNode> = nodes
            .iter()
            .map(|placed| (&placed.node.id, placed))
            .collect();
        flow.edges
            .iter()
            .filter_map(|edge| {
                let (from, to) = (*places.get(&edge.from)?, *places.get(&edge.to)?);
                let start = self
                    .camera
                    .world_to_screen(output_world(from, &edge.from_port));
                let end = self.camera.world_to_screen(input_port_world(to.pos));
                let cubic = WireCubic::between(start, end, self.camera.zoom);
                cubic
                    .control_bbox()
                    .padded(28.)
                    .intersects(canvas)
                    .then(|| self.painted_wire(edge, from, cubic, trace, ui))
            })
            .collect()
    }

    fn painted_wire(
        &self,
        edge: &Edge,
        from: &PlacedNode,
        cubic: WireCubic,
        trace: Option<&ResolvedTrace>,
        ui: UiColors,
    ) -> PaintedWire {
        let port = from
            .ports
            .iter()
            .find(|port| port.id == edge.from_port)
            .map_or(ui.text_muted, |port| port_tone_color(port.tone, ui));
        let hovered = self.interaction.is_none() && self.hovered_edge.as_ref() == Some(&edge.id);
        let passed = trace.is_some_and(|trace| trace.edges.contains(&edge.id));
        let off_path = !passed
            && trace.is_some_and(|trace| !trace.nodes.is_empty() || !trace.edges.is_empty());
        let running = passed
            && trace
                .and_then(|trace| trace.nodes.get(&edge.to))
                .is_some_and(|badge| badge.state == LiveNodeState::Running);
        let quiet = mix_opaque(canvas_bg(ui), port, 0.62);
        let (color, width) = if running {
            (ui.accent, 3.)
        } else if hovered {
            (port, 3.)
        } else if passed {
            (port, 2.6)
        } else if off_path {
            (UiColors::tint(quiet, 0.32), 2.)
        } else {
            (quiet, 2.)
        };
        let label = if hovered {
            edge.label
                .clone()
                .or_else(|| Some(port_label_for_node(&from.node.kind, &edge.from_port)))
        } else {
            edge.label
                .clone()
                .filter(|_| (cubic.p3.x - cubic.p0.x).abs() >= LABEL_ROOM)
        };
        PaintedWire {
            edge_id: edge.id.clone(),
            cubic,
            color,
            width,
            label,
            running,
            hovered,
        }
    }

    /// The wire being drawn: to the pointer, or to the block it would join.
    fn drawn_wire(&self, flow: &Flow, ui: UiColors) -> Option<DrawnWire> {
        let Some(CanvasInteraction::WireDraw(draw)) = &self.interaction else {
            return None;
        };
        let end = draw
            .snap_target
            .as_ref()
            .and_then(|id| flow.node(id))
            .map_or(draw.cursor_world, |node| {
                input_port_world(self.effective_node_pos(node))
            });
        let color = if draw.invalid_target.is_some() {
            ui.error
        } else if draw.snap_target.is_some() {
            ui.success
        } else {
            ui.accent
        };
        Some(DrawnWire {
            cubic: WireCubic::between(
                self.camera.world_to_screen(draw.start_world),
                self.camera.world_to_screen(end),
                self.camera.zoom,
            ),
            color,
        })
    }

    /// Keeps where the blocks and the wires are, for the gestures.
    fn remember_places(&self, nodes: &[PlacedNode], wires: &[PaintedWire]) {
        *self.wire_hit_cache.borrow_mut() = wires
            .iter()
            .map(|wire| (wire.edge_id.clone(), wire.cubic))
            .collect();
        *self.node_hit_rects.borrow_mut() = nodes
            .iter()
            .filter(|placed| placed.visible)
            .map(|placed| placed.screen)
            .collect();
        *self.node_world_rects.borrow_mut() = nodes
            .iter()
            .map(|placed| {
                let pos = placed.pos;
                (
                    placed.node.id.clone(),
                    Rect::from_xywh(pos.x, pos.y, NODE_WIDTH, placed.height),
                )
            })
            .collect();
    }

    /// The frame of a ⇧-drag that selects blocks.
    fn marquee_frame(&self, ui: UiColors) -> Option<AnyElement> {
        let Some(CanvasInteraction::Marquee(marquee)) = &self.interaction else {
            return None;
        };
        let frame = marquee.rect();
        Some(
            div()
                .absolute()
                .left(px(frame.min_x))
                .top(px(frame.min_y))
                .w(px(frame.width()))
                .h(px(frame.height()))
                .rounded(px(flux_base::components::RADIUS_XS))
                .border_1()
                .border_color(UiColors::tint(ui.accent, 0.7))
                .bg(UiColors::tint(ui.accent, 0.08))
                .into_any_element(),
        )
    }
}

/// Where a wire leaves the block.
pub(in crate::ui::canvas) fn output_world(placed: &PlacedNode, port: &str) -> Pt {
    output_port_world(placed.pos, placed.height, &placed.ports, port)
}

/// The groups from the largest to the smallest, so the title of one inside another lies over it;
/// a title that would land on one already there moves right past it.
fn spread_titles(mut zones: Vec<PaintedZone>, zoom: f32) -> Vec<PaintedZone> {
    zones.sort_by(|a, b| {
        let area = |zone: &PaintedZone| zone.world.width() * zone.world.height();
        area(b).total_cmp(&area(a))
    });
    let mut taken: Vec<Rect> = Vec::new();
    for zone in &mut zones {
        let (width, height) = zone_title_size(&zone.title, zoom);
        let mut title = Rect::from_xywh(zone.rect.min_x, zone.rect.min_y, width, height);
        while let Some(other) = taken.iter().find(|other| other.intersects(title)) {
            title = Rect::from_xywh(other.max_x + 8., title.min_y, width, height);
        }
        zone.title_left = title.min_x.min(zone.rect.max_x - 24.).max(zone.rect.min_x);
        taken.push(title);
    }
    zones
}
