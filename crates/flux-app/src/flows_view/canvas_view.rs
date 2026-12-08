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

use std::collections::HashMap;
use std::rc::Rc;

use flux_flow::{
    AgentSelection, ApprovalMode, EdgeId, Flow, FlowScope, Node, NodeId, NodeKind, PausePolicy,
    SandboxProfile, ZoneTone,
};
use gpui::{
    AnyElement, App, Bounds, BoxShadow, Context, Corners, Div, FontWeight, Hsla, IntoElement,
    MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, PathBuilder, PinchEvent, Pixels,
    ScrollDelta, ScrollWheelEvent, SharedString, Window, canvas, div, fill, linear_color_stop,
    linear_gradient, point, prelude::*, px, size,
};

use super::geometry::{
    CanvasCamera, NODE_WIDTH, OutputPortSpec, PORT_BOTTOM_PAD, PORT_IN_Y, PORT_RADIUS,
    PORT_ROW_GAP, PORT_ROW_H, PORT_TOP_PAD, PortTone, Pt, Rect, WireCubic, input_port_world,
    node_output_ports, output_port_world, resolved_node_height,
};
use super::{
    FlowsView, NodeTraceBadge, ResolvedTrace, format_duration_ms, plugin_short_name, port_label,
    trigger_label,
};
use crate::claude::{self, LimitLevel};
use crate::flow_service::{self, LiveNodeState};
use crate::flow_templates::TemplateKind;
use crate::i18n::{tr, trf};
use crate::icons::{self, IconName, icon};
use crate::motion;
use crate::region_guard::{self, Verdict};
use crate::settings::UiStyle;
use crate::theme::{self, UiColors};
use crate::ui::{self, RADIUS_MD, RADIUS_SM, RADIUS_XL};

/// Mixes two [`Hsla`] colors in RGBA space and forces full opacity for opaque canvas surfaces.
pub(super) fn mix_opaque(a: Hsla, b: Hsla, t: f32) -> Hsla {
    let t = t.clamp(0.0, 1.0);
    let ra = a.to_rgb();
    let rb = b.to_rgb();
    let mut mixed = Hsla::from(gpui::Rgba {
        r: ra.r + (rb.r - ra.r) * t,
        g: ra.g + (rb.g - ra.g) * t,
        b: ra.b + (rb.b - ra.b) * t,
        a: 1.0,
    });
    mixed.a = 1.0;
    mixed
}

/// Canvas surface color derived strictly from `UiColors` tokens (deep on Night, soft cool on Day).
pub(super) fn canvas_bg(ui: UiColors) -> Hsla {
    mix_opaque(ui.island, ui.frame, 0.55)
}

/// Semantic accent color for each [`NodeKind`], derived solely from [`UiColors`].
pub(super) fn node_accent_color(kind: &NodeKind, ui: UiColors) -> Hsla {
    match kind {
        NodeKind::Trigger(cfg) => {
            if cfg.plugin_id == "flux.yandex" {
                ui.amber
            } else if cfg.plugin_id == "flux.fluxgram" {
                ui.cyan
            } else {
                ui.info
            }
        }
        NodeKind::Guard(_) => ui.amber,
        NodeKind::QuotaRouter(_) => ui.orange,
        NodeKind::Agent(_) => ui.accent,
        NodeKind::Approval(_) => ui.warning,
        NodeKind::PluginAction(_) => ui.success,
        NodeKind::FluxOp(_) => ui.violet,
    }
}

pub(super) fn node_icon_name(kind: &NodeKind) -> IconName {
    match kind {
        NodeKind::Trigger(cfg) => match cfg.plugin_id.as_str() {
            "flux.fluxgram" => IconName::Send,
            "flux.yandex" => {
                if cfg.trigger_id == "board-update" {
                    IconName::Board
                } else {
                    IconName::Bell
                }
            }
            _ => IconName::Bolt,
        },
        NodeKind::Guard(cfg) => {
            if cfg.quiet_hours.is_some() && cfg.cooldown_secs == 0 && cfg.max_streak == 0 {
                IconName::Moon
            } else {
                IconName::Filter
            }
        }
        NodeKind::QuotaRouter(_) => IconName::Gauge,
        NodeKind::Agent(_) => IconName::Agents,
        NodeKind::Approval(_) => IconName::Shield,
        NodeKind::PluginAction(cfg) => match (cfg.plugin_id.as_str(), cfg.tool_name.as_str()) {
            ("flux.fluxgram", _) => IconName::Chat,
            ("flux.yandex", "transition_task") => IconName::ArrowRight,
            ("flux.yandex", _) => IconName::Chat,
            ("flux.remote", _) => IconName::Phone,
            _ => IconName::Plug,
        },
        NodeKind::FluxOp(op) => match op {
            flux_flow::FluxOpConfig::ProjectCheck { .. } => IconName::Terminal,
            flux_flow::FluxOpConfig::GitWorktree { .. } => IconName::Branch,
            flux_flow::FluxOpConfig::Notify { .. } => IconName::Bell,
            flux_flow::FluxOpConfig::RouteProjectGroup => IconName::Folder,
        },
    }
}

pub(super) fn node_category_label(kind: &NodeKind) -> &'static str {
    match kind {
        NodeKind::Trigger(_) => tr("Trigger"),
        NodeKind::Guard(_) => tr("Guard"),
        NodeKind::QuotaRouter(_) => tr("Quotas"),
        NodeKind::Agent(_) => tr("Agent"),
        NodeKind::Approval(_) => tr("Control"),
        NodeKind::PluginAction(_) => tr("Action"),
        NodeKind::FluxOp(_) => "Flux",
    }
}

pub(super) fn node_source_label(kind: &NodeKind) -> &'static str {
    match kind {
        NodeKind::Trigger(cfg) => plugin_short_name(&cfg.plugin_id),
        NodeKind::PluginAction(cfg) => plugin_short_name(&cfg.plugin_id),
        NodeKind::Agent(_) => tr("Agents"),
        NodeKind::Guard(_) | NodeKind::QuotaRouter(_) | NodeKind::Approval(_) => tr("Flux Core"),
        NodeKind::FluxOp(_) => "Flux",
    }
}

fn port_tone_color(tone: PortTone, ui: UiColors) -> Hsla {
    match tone {
        PortTone::TriggerTelegram => ui.cyan,
        PortTone::TriggerTracker => ui.amber,
        PortTone::Success => ui.success,
        PortTone::Accent => ui.accent,
        PortTone::Info => ui.info,
        PortTone::Error => ui.error,
        PortTone::Muted => ui.dim,
    }
}

fn zone_tone_color(tone: ZoneTone, ui: UiColors) -> Hsla {
    match tone {
        ZoneTone::Input => ui.cyan,
        ZoneTone::Autonomous => ui.success,
        ZoneTone::Approval => ui.warning,
        ZoneTone::Neutral => ui.dim,
    }
}

/// Precomputed wire geometry used by both the paint canvas and wire label pills.
#[derive(Clone)]
struct PaintedWire {
    edge_id: EdgeId,
    cubic: WireCubic,
    from_color: Hsla,
    to_color: Hsla,
    label: Option<String>,
    traced: bool,
    hovered: bool,
}

/// Precomputed zone geometry for canvas painting.
#[derive(Clone)]
struct PaintedZone {
    rect: Rect,
    color: Hsla,
    title: String,
}

impl FlowsView {
    /// Renders the full-bleed interactive canvas layer (backdrop, zones, wires, nodes, empty card).
    pub(super) fn render_canvas_stage(
        &self,
        flow: Option<&Flow>,
        trace: Option<&ResolvedTrace>,
        metrics: super::OverlayMetrics,
        kill_switch: bool,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let style = ui::style(cx);
        let bg = canvas_bg(ui);
        let is_light = bg.l > 0.5;
        let camera = self.camera;
        let is_panning = self.pan_drag.is_some();
        let viewport_cell = self.viewport_bounds.clone();
        let measured = self.measured_heights.borrow();

        // Count enabled agents once for accurate quota height fallback.
        let enabled_agent_count = crate::agent_registry::enabled_factories(cx).len().max(1);

        let mut zones_paint = Vec::new();
        let mut wires_paint = Vec::new();
        let mut node_port_cache: HashMap<NodeId, (f32, Vec<OutputPortSpec>)> = HashMap::new();
        let mut visible_nodes: Vec<(&Node, f32, Vec<OutputPortSpec>)> = Vec::new();
        let mut visible_rects: Vec<Rect> = Vec::new();

        let vp_bounds = viewport_cell.get();
        let vp_screen = Rect::from_xywh(
            0.0,
            0.0,
            f32::from(vp_bounds.size.width).max(1600.0),
            f32::from(vp_bounds.size.height).max(1000.0),
        );

        if let Some(flow) = flow {
            for node in &flow.nodes {
                let ports = node_output_ports(flow, node);
                let extra_banner = self.node_has_extra_banner(flow, node, trace, cx);
                let h = resolved_node_height(
                    node,
                    &measured,
                    ports.len(),
                    enabled_agent_count,
                    extra_banner,
                );
                let screen_rect = camera.world_rect_to_screen(Rect::from_xywh(
                    node.position.x,
                    node.position.y,
                    NODE_WIDTH,
                    h,
                ));
                if screen_rect.padded(48.0).intersects(vp_screen) {
                    visible_nodes.push((node, h, ports.clone()));
                    visible_rects.push(screen_rect);
                }
                node_port_cache.insert(node.id.clone(), (h, ports));
            }

            // Paint semantic zones, auto-expanding their bottom slightly if a live banner
            // (e.g. country pause or active chat strip) makes an enclosed node taller.
            for zone in &flow.zones {
                let mut max_bottom = zone.y + zone.height;
                for node in &flow.nodes {
                    let in_x = node.position.x >= zone.x - 8.0
                        && node.position.x + NODE_WIDTH <= zone.x + zone.width + 8.0;
                    let in_y = node.position.y >= zone.y - 8.0
                        && node.position.y <= zone.y + zone.height + 8.0;
                    if in_x && in_y {
                        let nh = node_port_cache.get(&node.id).map_or(140.0, |(h, _)| *h);
                        max_bottom = max_bottom.max(node.position.y + nh + 22.0);
                    }
                }
                let rect = camera.world_rect_to_screen(Rect::from_xywh(
                    zone.x,
                    zone.y,
                    zone.width,
                    max_bottom - zone.y,
                ));
                if rect.padded(24.0).intersects(vp_screen) {
                    zones_paint.push(PaintedZone {
                        rect,
                        color: zone_tone_color(zone.tone, ui),
                        title: zone.title.clone(),
                    });
                }
            }

            for edge in &flow.edges {
                let (Some(from_node), Some(to_node)) = (flow.node(&edge.from), flow.node(&edge.to))
                else {
                    continue;
                };
                let (from_h, from_ports) = node_port_cache
                    .get(&edge.from)
                    .cloned()
                    .unwrap_or_else(|| (140.0, Vec::new()));
                let p0_world = output_port_world(from_node, from_h, &from_ports, &edge.from_port);
                let p3_world = input_port_world(to_node);
                let p0 = camera.world_to_screen(p0_world);
                let p3 = camera.world_to_screen(p3_world);
                let cubic = WireCubic::between(p0, p3, 56.0 * camera.zoom);
                if !cubic.control_bbox().padded(28.0).intersects(vp_screen) {
                    continue;
                }
                let from_color = from_ports
                    .iter()
                    .find(|p| p.id == edge.from_port)
                    .map(|p| port_tone_color(p.tone, ui))
                    .unwrap_or_else(|| node_accent_color(&from_node.kind, ui));
                let to_color = node_accent_color(&to_node.kind, ui);
                let traced = trace.is_some_and(|t| t.edges.contains(&edge.id));
                let hovered = self.hovered_edge.as_ref() == Some(&edge.id);
                // Only show a wire midpoint pill for explicit edge labels or on hover, and only
                // when there is horizontal breathing room between the connected cards.
                let label = if hovered {
                    edge.label
                        .clone()
                        .or_else(|| Some(port_label(&edge.from_port).to_string()))
                } else if (p3.x - p0.x).abs() >= 54.0 {
                    edge.label.clone()
                } else {
                    None
                };
                wires_paint.push(PaintedWire {
                    edge_id: edge.id.clone(),
                    cubic,
                    from_color,
                    to_color,
                    label,
                    traced,
                    hovered,
                });
            }
        }
        drop(measured);

        // Cache screen wires and visible node bounds for 2-stage hover hit-testing on mouse move.
        {
            let mut hit_cache = self.wire_hit_cache.borrow_mut();
            hit_cache.clear();
            for w in &wires_paint {
                hit_cache.push((w.edge_id.clone(), w.cubic));
            }
        }
        {
            let mut rects = self.node_hit_rects.borrow_mut();
            *rects = visible_rects;
        }

        let has_trace = trace.is_some_and(|t| !t.edges.is_empty() || !t.nodes.is_empty());
        let pulse_phase =
            (trace.is_some_and(|t| t.running) && motion::enabled()).then_some(self.pulse_phase);
        let canvas_layer = self.build_backdrop_and_wires_canvas(
            bg,
            is_light,
            ui,
            camera,
            zones_paint.clone(),
            wires_paint.clone(),
            has_trace,
            pulse_phase,
        );

        let zone_labels: Vec<AnyElement> = zones_paint
            .into_iter()
            .map(|zone| {
                let z = camera.zoom;
                let font_px = (10.0 * z).clamp(7.0, 14.0);
                let dot_px = (6.0 * z).clamp(4.0, 9.0);
                div()
                    .absolute()
                    .left(px(zone.rect.min_x + 14.0 * z))
                    .top(px(zone.rect.min_y + 10.0 * z))
                    .flex()
                    .items_center()
                    .gap(px((6.0 * z).max(3.0)))
                    .child(
                        div()
                            .flex_none()
                            .size(px(dot_px))
                            .rounded_full()
                            .bg(zone.color),
                    )
                    .child(
                        div()
                            .text_size(px(font_px))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(ui.dim)
                            .child(zone.title.to_uppercase()),
                    )
                    .into_any_element()
            })
            .collect();

        let wire_pills: Vec<AnyElement> = wires_paint
            .into_iter()
            .filter_map(|wire| {
                let label = wire.label?;
                if camera.zoom < 0.45 && !wire.traced && !wire.hovered {
                    return None;
                }
                let mid = wire.cubic.midpoint();
                let z = camera.zoom;
                let font_px = (10.5 * z).clamp(8.0, 14.0);
                let pill_bg = mix_opaque(ui.elevated, bg, 0.2);
                let border = if wire.traced {
                    ui.accent
                } else if wire.hovered {
                    ui.focus_border
                } else {
                    ui.divider
                };
                let text_col = if wire.traced || wire.hovered {
                    ui.foreground
                } else if has_trace {
                    UiColors::tint(ui.text_muted, 0.45)
                } else {
                    ui.text_muted
                };
                // Approximate half width/height so the pill centers on the midpoint cleanly.
                let est_w = (label.chars().count() as f32 * font_px * 0.58 + 16.0 * z).max(36.0);
                let est_h = (font_px + 8.0 * z).max(16.0);
                Some(
                    div()
                        .absolute()
                        .left(px(mid.x - est_w * 0.5))
                        .top(px(mid.y - est_h * 0.5))
                        .px(px((7.0 * z).max(4.0)))
                        .py(px((2.0 * z).max(1.0)))
                        .rounded(px((10.0 * z).max(6.0)))
                        .bg(pill_bg)
                        .border_1()
                        .border_color(border)
                        .text_size(px(font_px))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(text_col)
                        .whitespace_nowrap()
                        .child(label)
                        .into_any_element(),
                )
            })
            .collect();

        let node_elements: Vec<AnyElement> = match flow {
            Some(flow) => visible_nodes
                .into_iter()
                .map(|(node, _h, ports)| {
                    self.render_node_card(flow, node, &ports, trace, kill_switch, style, ui, cx)
                        .into_any_element()
                })
                .collect(),
            None => Vec::new(),
        };

        let show_empty_card = flow.is_none_or(|f| f.nodes.is_empty());

        div()
            .id("flows-canvas-viewport")
            .relative()
            .size_full()
            .overflow_hidden()
            .bg(bg)
            .when(kill_switch, |el| {
                el.border_2().border_color(UiColors::tint(ui.error, 0.48))
            })
            .when(is_panning, |el| el.cursor_grabbing())
            .when(!is_panning, |el| el.cursor_grab())
            .on_mouse_down(MouseButton::Left, cx.listener(Self::on_canvas_mouse_down))
            .on_mouse_move(cx.listener(Self::on_canvas_mouse_move))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::on_canvas_mouse_up))
            .on_mouse_up_out(MouseButton::Left, cx.listener(Self::on_canvas_mouse_up))
            .on_scroll_wheel(cx.listener(Self::on_canvas_wheel))
            .on_pinch(cx.listener(Self::on_canvas_pinch))
            // Layer 1: dot grid + dashed zones + gradient Bezier wires + live run pulse
            .child(canvas_layer)
            // Layer 2: zone headers & wire labels
            .children(zone_labels)
            .children(wire_pills)
            // Layer 3: interactive semantic node cards
            .children(node_elements)
            // Empty canvas card when no flows exist or a flow has zero nodes
            .when(show_empty_card, |stage| {
                stage.child(self.render_empty_canvas_card(flow.is_some(), metrics, style, ui, cx))
            })
    }

    #[allow(clippy::too_many_arguments)]
    fn build_backdrop_and_wires_canvas(
        &self,
        bg: Hsla,
        is_light: bool,
        ui: UiColors,
        camera: CanvasCamera,
        zones: Vec<PaintedZone>,
        wires: Vec<PaintedWire>,
        has_trace: bool,
        pulse_phase: Option<f32>,
    ) -> AnyElement {
        let viewport_cell = self.viewport_bounds.clone();
        canvas(
            move |bounds, _window, _cx| {
                viewport_cell.set(bounds);
                bounds
            },
            move |bounds, _, window, _cx| {
                paint_canvas_scene(
                    bounds,
                    bg,
                    is_light,
                    ui,
                    camera,
                    &zones,
                    &wires,
                    has_trace,
                    pulse_phase,
                    window,
                );
            },
        )
        .absolute()
        .inset_0()
        .size_full()
        .into_any_element()
    }

    /// Renders one semantic node card on the canvas with synced port dots and height measurement.
    #[allow(clippy::too_many_arguments)]
    fn render_node_card(
        &self,
        flow: &Flow,
        node: &Node,
        ports: &[OutputPortSpec],
        trace: Option<&ResolvedTrace>,
        kill_switch: bool,
        style: UiStyle,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let z = self.camera.zoom;
        let screen = self
            .camera
            .world_to_screen(Pt::new(node.position.x, node.position.y));
        let card_w = NODE_WIDTH * z;
        let radius = (12.0 * z).clamp(4.0, 18.0);
        let accent = node_accent_color(&node.kind, ui);
        let is_trigger = matches!(node.kind, NodeKind::Trigger(_));
        let is_selected = self.selected_node.as_ref() == Some(&node.id);
        let is_live_flow = flow.enabled && !kill_switch;
        let has_trace = trace.is_some_and(|t| !t.nodes.is_empty());
        let node_trace = trace.and_then(|t| t.nodes.get(&node.id));
        let dimmed = has_trace && node_trace.is_none();

        let (border_color, ring_shadow) = if let Some(badge) = node_trace {
            match badge.state {
                LiveNodeState::Running => (ui.accent, Some(UiColors::tint(ui.accent, 0.34))),
                LiveNodeState::Done { .. } => (
                    UiColors::tint(ui.success, 0.65),
                    Some(UiColors::tint(ui.success, 0.20)),
                ),
                LiveNodeState::WaitingApproval => (
                    UiColors::tint(ui.warning, 0.85),
                    Some(UiColors::tint(ui.warning, 0.26)),
                ),
                LiveNodeState::Rejected | LiveNodeState::Failed => (
                    UiColors::tint(ui.error, 0.85),
                    Some(UiColors::tint(ui.error, 0.24)),
                ),
            }
        } else if is_selected {
            (ui.accent, Some(ui.focus_ring))
        } else {
            (ui.elevated_border, None)
        };

        let mut shadows = Vec::new();
        if let Some(ring) = ring_shadow {
            shadows.push(BoxShadow {
                color: ring,
                offset: point(px(0.), px(0.)),
                blur_radius: px(0.),
                spread_radius: px((3.0 * z).clamp(1.5, 4.0)),
            });
        }
        if style == UiStyle::Islands {
            shadows.push(BoxShadow {
                color: UiColors::tint(ui.shadow, 0.34),
                offset: point(px(0.), px(2. * z)),
                blur_radius: px(6. * z),
                spread_radius: px(0.),
            });
            shadows.push(BoxShadow {
                color: UiColors::tint(ui.shadow, 0.45),
                offset: point(px(0.), px(10. * z)),
                blur_radius: px(24. * z),
                spread_radius: px(-6. * z),
            });
        } else {
            shadows.push(BoxShadow {
                color: UiColors::tint(ui.shadow, 0.16),
                offset: point(px(0.), px(2. * z)),
                blur_radius: px(6. * z),
                spread_radius: px(0.),
            });
        }

        let card_bg = Hsla {
            a: 0.96,
            ..ui.elevated
        };
        let port_bg = canvas_bg(ui);
        let port_size = (PORT_RADIUS * 2.0 * z).clamp(7.0, 18.0);
        let port_border = (2.0 * z).clamp(1.0, 3.0);

        // Measure actual rendered height after GPUI layout so output wires stay dead-center.
        let heights_ref = Rc::clone(&self.measured_heights);
        let measured_id = node.id.clone();
        let zoom_for_measure = z.max(0.01);
        let height_tracker = canvas(
            move |bounds, window, _cx| {
                let measured_world_h = f32::from(bounds.size.height) / zoom_for_measure;
                if measured_world_h.is_finite() && measured_world_h >= 40.0 {
                    let mut map = heights_ref.borrow_mut();
                    let changed = map
                        .get(&measured_id)
                        .is_none_or(|prev| (*prev - measured_world_h).abs() > 1.5);
                    if changed {
                        map.insert(measured_id.clone(), measured_world_h);
                        window.refresh();
                    }
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .inset_0();

        let node_id_click = node.id.clone();
        let node_header_icon = self.render_node_header_icon(node, trace, accent, z, ui, cx);
        let extra_widget = self.render_node_extra_widget(flow, node, trace, z, ui, cx);
        let chips = self.render_node_chips(flow, node, z, ui);

        let cat_font = (10.0 * z).clamp(5.5, 14.0);
        let title_font = (13.0 * z).clamp(6.8, 19.0);
        let desc_font = (11.5 * z).clamp(6.0, 16.0);
        let port_font = (11.0 * z).clamp(6.0, 15.0);

        let inner_card = div()
            .relative()
            .w_full()
            .rounded(px(radius))
            .bg(card_bg)
            .border_1()
            .border_color(border_color)
            .shadow(shadows)
            .flex()
            .flex_col()
            .child(height_tracker)
            // Header
            .child(
                div()
                    .px(px(11.0 * z))
                    .pt(px(9.0 * z))
                    .pb(px(8.0 * z))
                    .border_b_1()
                    .border_color(ui.divider)
                    .flex()
                    .items_center()
                    .gap(px(9.0 * z))
                    .child(node_header_icon)
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(px(1.5 * z))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(4.0 * z))
                                    .text_size(px(cat_font))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(
                                        div()
                                            .text_color(accent)
                                            .child(node_category_label(&node.kind).to_uppercase()),
                                    )
                                    .child(div().text_color(ui.dim).child("·"))
                                    .child(
                                        div()
                                            .truncate()
                                            .text_color(ui.dim)
                                            .child(node_source_label(&node.kind)),
                                    )
                                    .when(is_trigger && is_live_flow, |row| {
                                        row.child(
                                            div()
                                                .ml_auto()
                                                .flex_none()
                                                .flex()
                                                .items_center()
                                                .gap(px(3.5 * z))
                                                .text_color(ui.success)
                                                .font_weight(FontWeight::MEDIUM)
                                                .child(
                                                    div()
                                                        .size(px((5.5 * z).clamp(3.5, 8.0)))
                                                        .rounded_full()
                                                        .bg(ui.success),
                                                )
                                                .when(z >= 0.56, |pill| {
                                                    pill.child(tr("Listening"))
                                                }),
                                        )
                                    }),
                            )
                            .child(
                                div()
                                    .truncate()
                                    .text_size(px(title_font))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(ui.foreground)
                                    .child(node.title.clone()),
                            ),
                    ),
            )
            // Body (description + semantic widget + chips)
            .child(
                div()
                    .px(px(11.0 * z))
                    .py(px(8.0 * z))
                    .flex()
                    .flex_col()
                    .gap(px(7.0 * z))
                    .when(!node.description.is_empty(), |body| {
                        body.child(
                            div()
                                .text_size(px(desc_font))
                                .line_height(px(desc_font * 1.38))
                                .text_color(ui.text_muted)
                                .child(node.description.clone()),
                        )
                    })
                    .children(extra_widget)
                    .when(!chips.is_empty(), |body| {
                        body.child(div().flex().flex_wrap().gap(px(4.0 * z)).children(chips))
                    }),
            )
            // Output ports footer
            .when(!ports.is_empty(), |card| {
                card.child(
                    div()
                        .border_t_1()
                        .border_color(ui.divider)
                        .px(px(11.0 * z))
                        .pt(px(PORT_TOP_PAD * z))
                        .pb(px(PORT_BOTTOM_PAD * z))
                        .flex()
                        .flex_col()
                        .gap(px(PORT_ROW_GAP * z))
                        .children(ports.iter().map(|port| {
                            let pcol = port_tone_color(port.tone, ui);
                            div()
                                .relative()
                                .h(px(PORT_ROW_H * z))
                                .flex()
                                .items_center()
                                .justify_end()
                                .pr(px(3.0 * z))
                                .text_size(px(port_font))
                                .text_color(ui.text_muted)
                                .child(port_label(&port.id))
                                // Port dot perched cleanly on the right edge of the card
                                .child(
                                    div()
                                        .absolute()
                                        .right(px(-(11.0 * z + port_size * 0.5)))
                                        .top(px((PORT_ROW_H * z - port_size) * 0.5))
                                        .size(px(port_size))
                                        .rounded_full()
                                        .bg(port_bg)
                                        .border(px(port_border))
                                        .border_color(pcol),
                                )
                        })),
                )
            });

        div()
            .id(SharedString::from(format!("canvas-node-{}", node.id.0)))
            .absolute()
            .left(px(screen.x))
            .top(px(screen.y))
            .w(px(card_w))
            .cursor_pointer()
            .when(dimmed, |el| el.opacity(0.42))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, _, cx| {
                    cx.stop_propagation();
                    this.select_node(node_id_click.clone(), true, cx);
                }),
            )
            .child(inner_card)
            // Semantic accent border following the card's exact rounded corner SDF (quarter-ellipse
            // in GPUI's quad shader): left accent bar for Triggers, top stripe for all other kinds.
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .rounded(px(radius))
                    .when(is_trigger, |bar| {
                        bar.border_l(px((3.0 * z).clamp(2.0, 5.0)))
                    })
                    .when(!is_trigger, |bar| {
                        bar.border_t(px((2.5 * z).clamp(1.5, 4.0)))
                    })
                    .border_color(accent),
            )
            // Input port dot on the left border (all non-trigger nodes)
            .when(!is_trigger, |wrap| {
                wrap.child(
                    div()
                        .absolute()
                        .left(px(-port_size * 0.5))
                        .top(px(PORT_IN_Y * z - port_size * 0.5))
                        .size(px(port_size))
                        .rounded_full()
                        .bg(port_bg)
                        .border(px(port_border))
                        .border_color(if is_selected { ui.accent } else { ui.dim }),
                )
            })
            // Floating trace status pill perched at top-right of the card
            .children(node_trace.map(|badge| render_trace_pill(badge, z, ui)))
    }

    fn render_node_header_icon(
        &self,
        node: &Node,
        trace: Option<&ResolvedTrace>,
        accent: Hsla,
        z: f32,
        ui: UiColors,
        cx: &App,
    ) -> AnyElement {
        let tile = (28.0 * z).clamp(16.0, 42.0);
        let glyph = (15.0 * z).clamp(10.0, 22.0);
        if let NodeKind::Agent(cfg) = &node.kind {
            // Circular agent avatar: specific agent brand, traced chosen agent, or multi-agent auto.
            let chosen_id = match &cfg.agent {
                AgentSelection::Specific { agent_id } => Some(agent_id.as_str()),
                AgentSelection::FromRouter => trace.and_then(|t| t.selected_agent.as_deref()),
            };
            if let Some(agent_id) = chosen_id
                && let Some(desc) = crate::agent_registry::descriptor(agent_id, cx)
            {
                let brand = icons::agent_brand_color(desc.brand_color);
                if matches!(desc.icon, flux_agent::AgentIcon::Claude) {
                    return div()
                        .flex_none()
                        .size(px(tile))
                        .rounded_full()
                        .bg(ui.claude)
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(icon(IconName::Claude, ui.on_accent).size(px(glyph)))
                        .into_any_element();
                }
                return div()
                    .flex_none()
                    .size(px(tile))
                    .rounded_full()
                    .bg(UiColors::tint(brand, 0.18))
                    .border_1()
                    .border_color(UiColors::tint(brand, 0.36))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(icons::agent_brand_icon(&desc, glyph))
                    .into_any_element();
            }
            return div()
                .flex_none()
                .size(px(tile))
                .rounded_full()
                .bg(ui.accent_soft)
                .border_1()
                .border_color(UiColors::tint(ui.accent, 0.38))
                .flex()
                .items_center()
                .justify_center()
                .child(icon(IconName::Agents, ui.accent_text).size(px(glyph)))
                .into_any_element();
        }

        div()
            .flex_none()
            .size(px(tile))
            .rounded(px((8.0 * z).clamp(4.0, 12.0)))
            .bg(UiColors::tint(accent, 0.16))
            .flex()
            .items_center()
            .justify_center()
            .child(icon(node_icon_name(&node.kind), accent).size(px(glyph)))
            .into_any_element()
    }

    fn node_has_extra_banner(
        &self,
        flow: &Flow,
        node: &Node,
        trace: Option<&ResolvedTrace>,
        cx: &App,
    ) -> bool {
        match &node.kind {
            NodeKind::QuotaRouter(cfg) => self.quota_region_banner(cfg, cx).is_some(),
            NodeKind::Agent(_) => self.agent_node_live_info(flow, node, trace, cx).is_some(),
            _ => false,
        }
    }

    fn render_node_extra_widget(
        &self,
        flow: &Flow,
        node: &Node,
        trace: Option<&ResolvedTrace>,
        z: f32,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        match &node.kind {
            NodeKind::QuotaRouter(cfg) => Some(self.render_quota_node_widget(cfg, z, ui, cx)),
            NodeKind::Agent(_) => self
                .agent_node_live_info(flow, node, trace, cx)
                .map(|info| self.render_agent_live_strip(info, z, ui, cx)),
            _ => None,
        }
    }

    fn render_quota_node_widget(
        &self,
        cfg: &flux_flow::QuotaRouterConfig,
        z: f32,
        ui: UiColors,
        cx: &App,
    ) -> AnyElement {
        let font_px = (10.5 * z).clamp(5.8, 14.0);
        let radius = (8.0 * z).clamp(4.0, 11.0);
        let region_banner = self.quota_region_banner(cfg, cx);

        let meter_box = div()
            .p(px(7.0 * z))
            .rounded(px(radius))
            .bg(ui.input_background)
            .border_1()
            .border_color(ui.divider)
            .flex()
            .flex_col()
            .gap(px(5.0 * z))
            .children(cfg.agents.iter().map(|cand| {
                let desc = crate::agent_registry::descriptor(&cand.agent_id, cx);
                let name = desc
                    .as_ref()
                    .map(|d| short_agent_name(d.id.as_str(), &d.name))
                    .unwrap_or_else(|| cand.agent_id.clone());
                let brand = desc
                    .as_ref()
                    .map(|d| {
                        if matches!(d.icon, flux_agent::AgentIcon::Claude) {
                            ui.claude
                        } else {
                            icons::agent_brand_color(d.brand_color)
                        }
                    })
                    .unwrap_or(ui.accent);
                let limits = claude::limits_for(&cand.agent_id, cx);
                let five_h = limits.and_then(|l| l.five_hour.as_ref());
                let pct = five_h.map(|w| claude::percent(w.utilization));
                let cap = 100u8.saturating_sub(cand.reserve_5h_pct);
                let blocked = matches!(
                    region_guard::verdict_for(&cand.agent_id, cx),
                    Verdict::Blocked(_) | Verdict::Unknown(_)
                );
                let bar_fraction = pct.map_or(0.0, |p| (p as f32 / 100.0).clamp(0.0, 1.0));
                let cap_fraction = (cap as f32 / 100.0).clamp(0.05, 0.98);
                let fill_color = if blocked {
                    ui.error
                } else {
                    match five_h.map(|w| claude::limit_level(w.utilization)) {
                        Some(LimitLevel::Critical) => ui.error,
                        Some(LimitLevel::Warning) => ui.warning,
                        _ => brand,
                    }
                };
                let right_text = if blocked {
                    tr("Paused").to_string()
                } else if let Some(p) = pct {
                    format!("{p}% / {cap}%")
                } else {
                    format!("— / {cap}%")
                };

                div()
                    .flex()
                    .items_center()
                    .gap(px(6.0 * z))
                    .text_size(px(font_px))
                    .child(
                        div()
                            .flex_none()
                            .min_w(px(44.0 * z))
                            .whitespace_nowrap()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(if blocked { ui.error } else { brand })
                            .child(name),
                    )
                    .child(
                        div()
                            .relative()
                            .flex_1()
                            .h(px((5.0 * z).clamp(2.5, 7.0)))
                            .rounded(px(3.0 * z))
                            .bg(ui.divider)
                            .child(
                                div()
                                    .h_full()
                                    .w(gpui::relative(bar_fraction))
                                    .rounded(px(3.0 * z))
                                    .bg(fill_color),
                            )
                            // Warning tick showing the 5h quota cap (100% - reserve)
                            .child(
                                div()
                                    .absolute()
                                    .top_0()
                                    .bottom_0()
                                    .left(gpui::relative(cap_fraction))
                                    .w(px((2.0 * z).clamp(1.0, 3.0)))
                                    .bg(ui.warning),
                            ),
                    )
                    .child(
                        div()
                            .flex_none()
                            .whitespace_nowrap()
                            .text_color(if blocked { ui.error } else { ui.text_muted })
                            .child(right_text),
                    )
            }));

        div()
            .flex()
            .flex_col()
            .gap(px(6.0 * z))
            .child(meter_box)
            .children(region_banner.map(|(is_err, text)| {
                let tone = if is_err { ui.error } else { ui.warning };
                div()
                    .px(px(8.0 * z))
                    .py(px(5.0 * z))
                    .rounded(px((7.0 * z).clamp(4.0, 10.0)))
                    .bg(UiColors::tint(tone, 0.13))
                    .border_1()
                    .border_color(UiColors::tint(tone, 0.36))
                    .flex()
                    .items_center()
                    .gap(px(5.0 * z))
                    .text_size(px((10.5 * z).clamp(5.8, 14.0)))
                    .text_color(tone)
                    .child(icon(IconName::Warning, tone).size(px((12.0 * z).clamp(7.0, 16.0))))
                    .child(div().flex_1().min_w_0().child(text))
            }))
            .into_any_element()
    }

    /// Evaluates live `RegionGuard` verdicts across candidate agents of a `QuotaRouter` node.
    fn quota_region_banner(
        &self,
        cfg: &flux_flow::QuotaRouterConfig,
        cx: &App,
    ) -> Option<(bool, String)> {
        if cfg.agents.is_empty() {
            return None;
        }
        let mut blocked_agents: Vec<(String, Option<String>)> = Vec::new();
        let mut allowed_any = false;
        let mut checking_any = false;

        for cand in &cfg.agents {
            let enabled = crate::settings::agent_config(&cand.agent_id, cx).enabled;
            if !enabled {
                continue;
            }
            match region_guard::verdict_for(&cand.agent_id, cx) {
                Verdict::Off | Verdict::Allowed(_) => allowed_any = true,
                Verdict::Checking => checking_any = true,
                Verdict::Blocked(check) => {
                    blocked_agents.push((cand.agent_id.clone(), Some(check.location.country)));
                }
                Verdict::Unknown(_) => {
                    blocked_agents.push((cand.agent_id.clone(), None));
                }
            }
        }

        if blocked_agents.is_empty() {
            return None;
        }
        let country = blocked_agents.iter().find_map(|(_, c)| c.clone());
        if !allowed_any && !checking_any {
            let msg = match country {
                Some(code) => trf("Country {0}: paused until route returns", &[&code]),
                None => tr("Blocked by country check").to_string(),
            };
            Some((true, msg))
        } else {
            let first = blocked_agents
                .first()
                .map(|(id, _)| {
                    crate::agent_registry::descriptor(id, cx)
                        .map(|d| short_agent_name(d.id.as_str(), &d.name))
                        .unwrap_or_else(|| id.clone())
                })
                .unwrap_or_default();
            let msg = match country {
                Some(code) => trf("{0} paused ({1}) · failover ready", &[&first, &code]),
                None => trf("{0} paused by country check", &[&first]),
            };
            Some((false, msg))
        }
    }

    fn agent_node_live_info(
        &self,
        flow: &Flow,
        node: &Node,
        trace: Option<&ResolvedTrace>,
        cx: &App,
    ) -> Option<AgentLiveStripInfo> {
        let model = self.model(cx)?;
        let m = model.read(cx);
        if let Some(active) = m.active_node_activity(&flow.id, &node.id, cx) {
            return Some(AgentLiveStripInfo {
                label: active.label,
                working: active.working,
                chat_target: active.session_id.map(|sid| (active.agent_id, sid)),
            });
        }
        // Surface the matching real run's session only if that run actually visited this node
        // (never fall back to an unrelated older run during a Dry Run or for off-path nodes).
        let run_entry = if let Some(t) = trace {
            if t.is_dry_run {
                None
            } else {
                t.run_id.as_ref().and_then(|rid| {
                    m.recent_runs()
                        .iter()
                        .find(|r| &r.run_id == rid && r.path.contains(&node.id))
                })
            }
        } else {
            m.recent_runs().iter().rev().find(|r| {
                r.flow_id == flow.id && r.session_id.is_some() && r.path.contains(&node.id)
            })
        };
        if let Some(entry) = run_entry
            && let (Some(agent_id), Some(session_id)) = (&entry.agent_id, &entry.session_id)
        {
            let dur_ms = entry
                .step_durations_ms
                .iter()
                .find(|(nid, _)| nid == &node.id)
                .map(|(_, ms)| *ms)
                .unwrap_or(0);
            let label = if dur_ms > 0 {
                trf("Done · {0}", &[&format_duration_ms(dur_ms)])
            } else {
                tr("Completed").to_string()
            };
            return Some(AgentLiveStripInfo {
                label,
                working: false,
                chat_target: Some((agent_id.clone(), session_id.clone())),
            });
        }
        None
    }

    fn render_agent_live_strip(
        &self,
        info: AgentLiveStripInfo,
        z: f32,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let font_px = (10.5 * z).clamp(5.8, 14.0);
        let dot_px = (6.0 * z).clamp(3.5, 8.0);
        let dot_color = if info.working { ui.accent } else { ui.success };

        div()
            .px(px(8.0 * z))
            .py(px(5.0 * z))
            .rounded(px((7.0 * z).clamp(4.0, 10.0)))
            .bg(ui.accent_soft)
            .border_1()
            .border_color(UiColors::tint(ui.accent, 0.28))
            .flex()
            .items_center()
            .gap(px(6.0 * z))
            .text_size(px(font_px))
            .child(
                div()
                    .flex_none()
                    .size(px(dot_px))
                    .rounded_full()
                    .bg(dot_color),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_color(ui.foreground)
                    .child(info.label),
            )
            .children(info.chat_target.map(|(agent_id, session_id)| {
                let sid_key = session_id.clone();
                div()
                    .id(SharedString::from(format!("node-open-chat-{sid_key}")))
                    .flex_none()
                    .px(px(4.0 * z))
                    .py(px(1.0 * z))
                    .rounded(px(4.0 * z))
                    .text_color(ui.accent_text)
                    .font_weight(FontWeight::SEMIBOLD)
                    .cursor_pointer()
                    .hover(move |s| s.bg(UiColors::tint(ui.accent, 0.20)))
                    .child(tr("Chat ↗"))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(cx.listener(move |_, _, _, cx| {
                        cx.stop_propagation();
                        let _ = flow_service::open_session_chat(&agent_id, &session_id, cx);
                    }))
            }))
            .into_any_element()
    }

    fn render_node_chips(&self, flow: &Flow, node: &Node, z: f32, ui: UiColors) -> Vec<AnyElement> {
        let mut chips = Vec::new();
        match &node.kind {
            NodeKind::Trigger(cfg) => {
                chips.push(node_chip(None, trigger_label(&cfg.trigger_id), None, z, ui));
                if cfg.filter_self {
                    chips.push(node_chip(None, tr("Ignore own"), None, z, ui));
                }
                let pause_lbl = match cfg.pause_policy {
                    PausePolicy::QueueAndRun => tr("Queue on pause"),
                    PausePolicy::WaitUntilStaleThenDigest { .. } => tr("30m → digest"),
                    PausePolicy::DropWhilePaused => tr("Skip on pause"),
                };
                chips.push(node_chip(None, pause_lbl, None, z, ui));
            }
            NodeKind::Guard(cfg) => {
                if cfg.cooldown_secs > 0 {
                    chips.push(node_chip(
                        None,
                        trf("Cooldown {0}s", &[&cfg.cooldown_secs.to_string()]),
                        None,
                        z,
                        ui,
                    ));
                }
                if cfg.max_streak > 0 {
                    chips.push(node_chip(
                        None,
                        trf("≤ {0} in a row", &[&cfg.max_streak.to_string()]),
                        Some(ui.warning),
                        z,
                        ui,
                    ));
                }
                if let Some(q) = cfg.quiet_hours {
                    chips.push(node_chip(
                        Some(IconName::Moon),
                        format!(
                            "{:02}:{:02}–{:02}:{:02}",
                            q.start_hour, q.start_minute, q.end_hour, q.end_minute
                        ),
                        Some(ui.violet),
                        z,
                        ui,
                    ));
                }
            }
            NodeKind::QuotaRouter(cfg) => {
                if cfg.keep_awake {
                    chips.push(node_chip(
                        Some(IconName::Bolt),
                        tr("Keep awake"),
                        Some(ui.success),
                        z,
                        ui,
                    ));
                }
            }
            NodeKind::Agent(cfg) => {
                let project_label =
                    cfg.project_override
                        .clone()
                        .unwrap_or_else(|| match &flow.scope {
                            FlowScope::Global => tr("Global").to_string(),
                            FlowScope::Project { project_id, .. } => project_id.clone(),
                            FlowScope::ProjectGroup { group_id } => group_id.clone(),
                        });
                chips.push(node_chip(
                    Some(IconName::Folder),
                    project_label,
                    None,
                    z,
                    ui,
                ));
                let (sandbox_lbl, sandbox_col) = match cfg.sandbox {
                    SandboxProfile::ReadOnly => (tr("Read-only"), Some(ui.success)),
                    SandboxProfile::Plan => (tr("Plan"), Some(ui.info)),
                    SandboxProfile::WorktreeCode => (tr("Worktree"), Some(ui.warning)),
                };
                chips.push(node_chip(None, sandbox_lbl, sandbox_col, z, ui));
                chips.push(node_chip(
                    None,
                    trf("≤ {0} turns", &[&cfg.max_turns.to_string()]),
                    None,
                    z,
                    ui,
                ));
            }
            NodeKind::Approval(cfg) => {
                let autonomous =
                    cfg.mode == ApprovalMode::FullAutonomy && flow.is_full_autonomy_valid();
                if autonomous {
                    chips.push(node_chip(
                        None,
                        tr("Full autonomy"),
                        Some(ui.success),
                        z,
                        ui,
                    ));
                } else {
                    chips.push(node_chip(
                        Some(IconName::Shield),
                        tr("With approval"),
                        Some(ui.warning),
                        z,
                        ui,
                    ));
                    chips.push(node_chip(None, "Flux Remote", None, z, ui));
                }
            }
            NodeKind::PluginAction(cfg) => {
                if cfg.write {
                    let autonomous =
                        cfg.approval == ApprovalMode::FullAutonomy && flow.is_full_autonomy_valid();
                    if autonomous {
                        chips.push(node_chip(
                            None,
                            tr("Full autonomy"),
                            Some(ui.success),
                            z,
                            ui,
                        ));
                    } else {
                        chips.push(node_chip(
                            Some(IconName::Shield),
                            tr("With approval"),
                            Some(ui.warning),
                            z,
                            ui,
                        ));
                    }
                } else {
                    chips.push(node_chip(None, tr("Autonomous"), Some(ui.success), z, ui));
                }
                chips.push(node_chip(None, cfg.tool_name.clone(), None, z, ui));
            }
            NodeKind::FluxOp(op) => {
                let lbl = match op {
                    flux_flow::FluxOpConfig::ProjectCheck { command, .. } => command.clone(),
                    flux_flow::FluxOpConfig::GitWorktree {
                        branch_template, ..
                    } => branch_template.clone(),
                    flux_flow::FluxOpConfig::Notify { .. } => tr("Notification").to_string(),
                    flux_flow::FluxOpConfig::RouteProjectGroup => tr("Project routing").to_string(),
                };
                chips.push(node_chip(None, lbl, Some(ui.violet), z, ui));
            }
        }
        chips
    }

    fn render_empty_canvas_card(
        &self,
        has_empty_flow: bool,
        metrics: super::OverlayMetrics,
        style: UiStyle,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let left_inset = if self.left_menu_open {
            metrics.pulse_left()
        } else {
            metrics.margin
        };
        let bottom_inset = if self.pulse_open {
            metrics.margin + metrics.pulse_h + 56.0
        } else {
            metrics.margin + 56.0
        };
        let card = div()
            .w(px(456.))
            .max_w(gpui::relative(0.9))
            .p_5()
            .flex()
            .flex_col()
            .items_center()
            .gap_3()
            .when(style == UiStyle::Islands, |d| {
                d.rounded(px(RADIUS_XL))
                    .bg(ui.elevated)
                    .border_1()
                    .border_color(ui.elevated_border)
                    .shadow(ui::popover_shadow(ui))
                    .child(ui::sheen(ui, RADIUS_XL))
            })
            .when(style == UiStyle::Flat, |d| {
                d.rounded(px(RADIUS_MD))
                    .bg(ui.elevated)
                    .border_1()
                    .border_color(ui.island_border)
            })
            .child(
                div()
                    .size(px(40.))
                    .rounded_full()
                    .bg(ui.accent_soft)
                    .border_1()
                    .border_color(UiColors::tint(ui.accent, 0.36))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(icon(IconName::Flows, ui.accent_text).size(px(19.))),
            )
            .child(
                div()
                    .text_size(px(theme::TEXT_LG))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(ui.foreground)
                    .child(if has_empty_flow {
                        tr("Empty workflow")
                    } else {
                        tr("Automate replies and routine checks")
                    }),
            )
            .child(
                div()
                    .text_size(px(theme::TEXT_SM))
                    .text_color(ui.text_muted)
                    .text_center()
                    .child(tr(
                        "Start from a safe read-only template. Every draft waits for your approval until you explicitly enable full autonomy.",
                    )),
            )
            .child(
                div()
                    .mt_1()
                    .w_full()
                    .flex()
                    .flex_wrap()
                    .justify_center()
                    .gap_2p5()
                    .child(self.empty_template_card(
                        "empty-template-telegram",
                        TemplateKind::TelegramResponder,
                        IconName::Send,
                        ui.cyan,
                        ui,
                        cx,
                    ))
                    .child(self.empty_template_card(
                        "empty-template-tracker",
                        TemplateKind::TrackerSummon,
                        IconName::Bell,
                        ui.amber,
                        ui,
                        cx,
                    )),
            );

        div()
            .absolute()
            .top(px(56.))
            .left(px(left_inset))
            .right(px(metrics.margin))
            .bottom(px(bottom_inset))
            .flex()
            .items_center()
            .justify_center()
            .child(card)
    }

    fn empty_template_card(
        &self,
        id: &'static str,
        kind: TemplateKind,
        glyph: IconName,
        tint: Hsla,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        div()
            .id(id)
            .w(px(196.))
            .p_3()
            .rounded(px(RADIUS_MD))
            .border_1()
            .border_color(ui.divider)
            .bg(ui.input_background)
            .flex()
            .flex_col()
            .gap_1p5()
            .cursor_pointer()
            .hover(move |s| s.bg(ui.hover).border_color(ui.accent))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .size(px(24.))
                            .rounded(px(RADIUS_SM))
                            .bg(UiColors::tint(tint, 0.16))
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(icon(glyph, tint).size(px(13.))),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_size(px(theme::TEXT_SM))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(ui.foreground)
                            .child(kind.title()),
                    ),
            )
            .child(
                div()
                    .text_size(px(theme::TEXT_XS))
                    .text_color(ui.text_muted)
                    .child(kind.subtitle()),
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                cx.stop_propagation();
                this.create_template(kind, cx);
            }))
    }

    // --- Canvas mouse & gesture handlers ---

    fn on_canvas_mouse_down(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        window.focus(&self.focus_handle);
        self.pan_drag = Some(super::PanDrag {
            start_window: event.position,
            orig_pan_x: self.camera.pan_x,
            orig_pan_y: self.camera.pan_y,
            moved: false,
        });
        cx.notify();
    }

    fn on_canvas_mouse_move(
        &mut self,
        event: &MouseMoveEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(drag) = &mut self.pan_drag {
            if event.pressed_button != Some(MouseButton::Left) {
                self.pan_drag = None;
                cx.notify();
                return;
            }
            let dx = f32::from(event.position.x - drag.start_window.x);
            let dy = f32::from(event.position.y - drag.start_window.y);
            if dx.abs() > 3.0 || dy.abs() > 3.0 {
                drag.moved = true;
            }
            self.camera.pan_x = drag.orig_pan_x + dx;
            self.camera.pan_y = drag.orig_pan_y + dy;
            cx.notify();
            return;
        }

        // Two-stage hover hit-test against visible wires (AABB → Bezier distance),
        // skipping wires concealed underneath a visible node card.
        let vp = self.viewport_bounds.get();
        let local = Pt::new(
            f32::from(event.position.x - vp.origin.x),
            f32::from(event.position.y - vp.origin.y),
        );
        let over_node = self
            .node_hit_rects
            .borrow()
            .iter()
            .any(|r| r.contains(local));
        let threshold = (10.0 * self.camera.zoom).clamp(7.0, 14.0);
        let hit = if over_node {
            None
        } else {
            let cache = self.wire_hit_cache.borrow();
            cache
                .iter()
                .filter_map(|(id, cubic)| cubic.hit_test(local, threshold).map(|d| (id, d)))
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map(|(id, _)| id.clone())
        };
        if hit != self.hovered_edge {
            self.hovered_edge = hit;
            cx.notify();
        }
    }

    fn on_canvas_mouse_up(
        &mut self,
        _event: &MouseUpEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(drag) = self.pan_drag.take() else {
            return;
        };
        if !drag.moved && self.inspector_open {
            self.inspector_open = false;
            self.selected_node = None;
        }
        cx.notify();
    }

    fn on_canvas_wheel(
        &mut self,
        event: &ScrollWheelEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        cx.stop_propagation();
        let vp = self.viewport_bounds.get();
        let cursor = Pt::new(
            f32::from(event.position.x - vp.origin.x),
            f32::from(event.position.y - vp.origin.y),
        );
        let zoom_gesture = event.modifiers.secondary()
            || event.modifiers.control
            || matches!(event.delta, ScrollDelta::Lines(_));
        if zoom_gesture {
            let dy = f32::from(event.delta.pixel_delta(px(28.0)).y).clamp(-80.0, 80.0);
            if dy.abs() < 0.01 {
                return;
            }
            let factor = (1.0 + dy * 0.0025).clamp(0.84, 1.18);
            self.camera.zoom_around(cursor, self.camera.zoom * factor);
        } else {
            let delta = event.delta.pixel_delta(px(20.0));
            self.camera.pan_x += f32::from(delta.x);
            self.camera.pan_y += f32::from(delta.y);
        }
        cx.notify();
    }

    fn on_canvas_pinch(
        &mut self,
        event: &PinchEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        cx.stop_propagation();
        if !event.delta.is_finite() || event.delta == 0.0 {
            return;
        }
        let vp = self.viewport_bounds.get();
        let cursor = Pt::new(
            f32::from(event.position.x - vp.origin.x),
            f32::from(event.position.y - vp.origin.y),
        );
        let factor = (1.0 + event.delta).clamp(0.5, 2.0);
        self.camera.zoom_around(cursor, self.camera.zoom * factor);
        cx.notify();
    }
}

struct AgentLiveStripInfo {
    label: String,
    working: bool,
    chat_target: Option<(String, String)>,
}

fn short_agent_name(id: &str, full_name: &str) -> String {
    match id {
        "claude" => "Claude".to_string(),
        "gemini" => "Gemini".to_string(),
        _ => full_name.to_string(),
    }
}

fn node_chip(
    glyph: Option<IconName>,
    text: impl Into<SharedString>,
    tone: Option<Hsla>,
    z: f32,
    ui: UiColors,
) -> AnyElement {
    let font_px = (10.5 * z).clamp(5.5, 14.0);
    let icon_px = (11.0 * z).clamp(6.0, 15.0);
    let (bg, border, fg) = match tone {
        Some(col) => (UiColors::tint(col, 0.13), UiColors::tint(col, 0.34), col),
        None => (ui.hover, ui.divider, ui.text_muted),
    };
    div()
        .px(px((6.0 * z).clamp(3.0, 9.0)))
        .py(px((2.0 * z).clamp(1.0, 4.0)))
        .rounded(px((5.0 * z).clamp(3.0, 8.0)))
        .bg(bg)
        .border_1()
        .border_color(border)
        .flex()
        .items_center()
        .gap(px((4.0 * z).clamp(2.0, 6.0)))
        .text_size(px(font_px))
        .text_color(fg)
        .children(glyph.map(|g| icon(g, fg).size(px(icon_px))))
        .child(text.into())
        .into_any_element()
}

fn render_trace_pill(badge: &NodeTraceBadge, z: f32, ui: UiColors) -> Div {
    let (bg, border, fg) = match badge.state {
        LiveNodeState::Running => (ui.accent, ui.accent, ui.on_accent),
        LiveNodeState::Done { .. } => (
            mix_opaque(ui.elevated, ui.success, 0.22),
            UiColors::tint(ui.success, 0.60),
            ui.success,
        ),
        LiveNodeState::WaitingApproval => (
            mix_opaque(ui.elevated, ui.warning, 0.22),
            UiColors::tint(ui.warning, 0.70),
            ui.warning,
        ),
        LiveNodeState::Rejected | LiveNodeState::Failed => (
            mix_opaque(ui.elevated, ui.error, 0.22),
            UiColors::tint(ui.error, 0.70),
            ui.error,
        ),
    };
    let h = (20.0 * z).clamp(13.0, 26.0);
    let font_px = (10.0 * z).clamp(6.5, 13.5);
    div()
        .absolute()
        .top(px(-h * 0.55))
        .right(px(10.0 * z))
        .h(px(h))
        .px(px((7.0 * z).clamp(4.0, 10.0)))
        .rounded(px(h * 0.5))
        .bg(bg)
        .border_1()
        .border_color(border)
        .flex()
        .items_center()
        .text_size(px(font_px))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(fg)
        .whitespace_nowrap()
        .child(badge.label.clone())
}

/// Paints the dot grid, dashed semantic zones, gradient cubic Bezier wires, and optional run pulse.
#[allow(clippy::too_many_arguments)]
fn paint_canvas_scene(
    bounds: Bounds<Pixels>,
    bg: Hsla,
    is_light: bool,
    ui: UiColors,
    camera: CanvasCamera,
    zones: &[PaintedZone],
    wires: &[PaintedWire],
    has_trace: bool,
    pulse_phase: Option<f32>,
    window: &mut Window,
) {
    let ox = f32::from(bounds.origin.x);
    let oy = f32::from(bounds.origin.y);
    let vw = f32::from(bounds.size.width);
    let vh = f32::from(bounds.size.height);
    if vw <= 1.0 || vh <= 1.0 {
        return;
    }

    // 1. Subtle ambient dot grid anchored to world coordinates (power-of-two spacing cap keeps
    //    quad count low even on large HiDPI displays when zoomed out).
    let mut step = (28.0 * camera.zoom).max(2.0);
    while step < 22.0 {
        step *= 2.0;
    }
    let dot_size = (1.8 * camera.zoom).clamp(1.2, 2.6);
    let dot_alpha = if is_light { 0.22 } else { 0.16 };
    let dot_color = UiColors::tint(ui.text_muted, dot_alpha);
    let start_x = camera.pan_x.rem_euclid(step);
    let start_y = camera.pan_y.rem_euclid(step);
    let mut y = start_y;
    while y < vh {
        let mut x = start_x;
        while x < vw {
            window.paint_quad(fill(
                Bounds::new(
                    point(px(ox + x - dot_size * 0.5), px(oy + y - dot_size * 0.5)),
                    size(px(dot_size), px(dot_size)),
                ),
                dot_color,
            ));
            x += step;
        }
        y += step;
    }

    // 2. Semantic zone backdrops + dashed rounded borders.
    let zone_fill_alpha = if is_light { 0.055 } else { 0.035 };
    let zone_border_alpha = if is_light { 0.28 } else { 0.22 };
    let zone_radius = (16.0 * camera.zoom).clamp(6.0, 24.0);
    for zone in zones {
        let zx = ox + zone.rect.min_x;
        let zy = oy + zone.rect.min_y;
        let zw = zone.rect.width();
        let zh = zone.rect.height();
        if zw < 8.0 || zh < 8.0 {
            continue;
        }
        let mut quad = fill(
            Bounds::new(point(px(zx), px(zy)), size(px(zw), px(zh))),
            UiColors::tint(zone.color, zone_fill_alpha),
        );
        quad.corner_radii = Corners::all(px(zone_radius));
        window.paint_quad(quad);

        let dash_on = (6.0 * camera.zoom).clamp(3.0, 10.0);
        let dash_off = (5.0 * camera.zoom).clamp(2.5, 8.0);
        if let Some(border_path) =
            build_rounded_rect_stroke(zx, zy, zw, zh, zone_radius, 1.0, &[dash_on, dash_off])
        {
            window.paint_path(border_path, UiColors::tint(zone.color, zone_border_alpha));
        }
    }

    // 3. Gradient cubic Bezier wires (`PathBuilder::cubic_bezier_to` + `linear_gradient`).
    let halo_color = UiColors::tint(bg, if is_light { 0.85 } else { 0.72 });
    for wire in wires {
        let p0 = point(px(ox + wire.cubic.p0.x), px(oy + wire.cubic.p0.y));
        let c1 = point(px(ox + wire.cubic.c1.x), px(oy + wire.cubic.c1.y));
        let c2 = point(px(ox + wire.cubic.c2.x), px(oy + wire.cubic.c2.y));
        let p3 = point(px(ox + wire.cubic.p3.x), px(oy + wire.cubic.p3.y));

        // Subtle casing halo under the wire so crossing curves stay readable.
        let mut halo = PathBuilder::stroke(px((5.2 * camera.zoom).clamp(3.0, 8.0)));
        halo.move_to(p0);
        halo.cubic_bezier_to(p3, c1, c2);
        if let Ok(path) = halo.build() {
            window.paint_path(path, halo_color);
        }

        let dimmed = has_trace && !wire.traced && !wire.hovered;
        let alpha = if dimmed { 0.22 } else { 1.0 };
        let c_from = UiColors::tint(wire.from_color, alpha);
        let c_to = UiColors::tint(wire.to_color, alpha);
        let angle = wire.cubic.gradient_angle_deg();

        if wire.traced {
            let mut glow = PathBuilder::stroke(px((6.5 * camera.zoom).clamp(4.0, 10.0)));
            glow.move_to(p0);
            glow.cubic_bezier_to(p3, c1, c2);
            if let Ok(path) = glow.build() {
                window.paint_path(
                    path,
                    linear_gradient(
                        angle,
                        linear_color_stop(UiColors::tint(wire.from_color, 0.24), 0.0),
                        linear_color_stop(UiColors::tint(wire.to_color, 0.24), 1.0),
                    ),
                );
            }
        }

        let width = if wire.traced || wire.hovered {
            (3.2 * camera.zoom).clamp(1.8, 5.0)
        } else {
            (2.2 * camera.zoom).clamp(1.3, 3.6)
        };
        let mut stroke = PathBuilder::stroke(px(width));
        stroke.move_to(p0);
        stroke.cubic_bezier_to(p3, c1, c2);
        if let Ok(path) = stroke.build() {
            window.paint_path(
                path,
                linear_gradient(
                    angle,
                    linear_color_stop(c_from, 0.0),
                    linear_color_stop(c_to, 1.0),
                ),
            );
        }

        // Animated pulse beads ONLY while a live/dry run is active.
        if let Some(phase) = pulse_phase
            && wire.traced
        {
            for offset in [0.0_f32, 0.5_f32] {
                let t = (phase + offset).fract();
                let pt = wire.cubic.point_at(t);
                let glow_r = (6.0 * camera.zoom).clamp(3.5, 9.0);
                let core_r = (3.0 * camera.zoom).clamp(2.0, 5.0);
                let mut halo_q = fill(
                    Bounds::new(
                        point(px(ox + pt.x - glow_r), px(oy + pt.y - glow_r)),
                        size(px(glow_r * 2.0), px(glow_r * 2.0)),
                    ),
                    UiColors::tint(wire.to_color, 0.38),
                );
                halo_q.corner_radii = Corners::all(px(glow_r));
                window.paint_quad(halo_q);

                let mut core_q = fill(
                    Bounds::new(
                        point(px(ox + pt.x - core_r), px(oy + pt.y - core_r)),
                        size(px(core_r * 2.0), px(core_r * 2.0)),
                    ),
                    ui.on_accent,
                );
                core_q.corner_radii = Corners::all(px(core_r));
                window.paint_quad(core_q);
            }
        }
    }
}

fn build_rounded_rect_stroke(
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    radius: f32,
    stroke_w: f32,
    dash: &[f32],
) -> Option<gpui::Path<Pixels>> {
    let r = radius.min(w * 0.5).min(h * 0.5);
    let mut pb = PathBuilder::stroke(px(stroke_w)).dash_array(&[px(dash[0]), px(dash[1])]);
    pb.move_to(point(px(x + r), px(y)));
    pb.line_to(point(px(x + w - r), px(y)));
    pb.curve_to(point(px(x + w), px(y + r)), point(px(x + w), px(y)));
    pb.line_to(point(px(x + w), px(y + h - r)));
    pb.curve_to(point(px(x + w - r), px(y + h)), point(px(x + w), px(y + h)));
    pb.line_to(point(px(x + r), px(y + h)));
    pb.curve_to(point(px(x), px(y + h - r)), point(px(x), px(y + h)));
    pb.line_to(point(px(x), px(y + r)));
    pb.curve_to(point(px(x + r), px(y)), point(px(x), px(y)));
    pb.close();
    pb.build().ok()
}
