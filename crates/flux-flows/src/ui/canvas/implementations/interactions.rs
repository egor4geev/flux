use flux_flow::NodeId;
use gpui::{
    Context, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, PinchEvent, Pixels,
    ScrollDelta, ScrollWheelEvent, Window, px,
};

use crate::ui::editor::{self, CanvasInteraction, FlowsView, WireDraw};
use crate::view::geometry::{NODE_WIDTH, Pt, can_connect};

impl FlowsView {
    // --- Canvas mouse & gesture handlers ---

    pub(super) fn start_wire_draw(
        &mut self,
        from_node: NodeId,
        from_port: String,
        start_world: Pt,
        cx: &mut Context<Self>,
    ) {
        self.hovered_edge = None;
        self.interaction = Some(CanvasInteraction::WireDraw(WireDraw {
            from_node,
            from_port,
            start_world,
            cursor_world: start_world,
            snap_target: None,
            invalid_target: None,
        }));
        cx.notify();
    }

    pub(super) fn on_canvas_mouse_down(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        window.focus(&self.focus_handle);
        self.commit_zone_rename(cx);
        if event.modifiers.shift {
            let vp = self.viewport_bounds.get();
            let local = Pt::new(
                f32::from(event.position.x - vp.origin.x),
                f32::from(event.position.y - vp.origin.y),
            );
            self.start_marquee(local, cx);
            return;
        }
        self.interaction = Some(CanvasInteraction::Pan(editor::PanDrag {
            start_window: event.position,
            orig_pan_x: self.camera.pan_x,
            orig_pan_y: self.camera.pan_y,
            moved: false,
        }));
        cx.notify();
    }

    /// The end of a new wire follows the pointer and sticks to a block it may go to.
    fn drag_wire(&mut self, local: Pt, cx: &mut Context<Self>) {
        let world_pt = self.camera.screen_to_world(local);
        let Some(CanvasInteraction::WireDraw(wire)) = &self.interaction else {
            return;
        };
        let target = self
            .node_world_rects
            .borrow()
            .iter()
            .rev()
            .find(|(id, rect)| id != &wire.from_node && rect.padded(16.0).contains(world_pt))
            .map(|(id, _)| id.clone());
        let verdict = target.and_then(|id| {
            let flow = self.current_flow(cx)?;
            Some((
                can_connect(&flow, &wire.from_node, &wire.from_port, &id),
                id,
            ))
        });
        if let Some(CanvasInteraction::WireDraw(wire)) = &mut self.interaction {
            wire.cursor_world = world_pt;
            (wire.snap_target, wire.invalid_target) = match verdict {
                Some((Ok(()), id)) => (Some(id), None),
                Some((Err(reason), id)) => (None, Some((id, reason))),
                None => (None, None),
            };
        }
        cx.notify();
    }

    /// Global mouse-move handler mounted on the outer `FlowsView` so dragging nodes, wires, or
    /// catalog blocks stays fluid even when the pointer crosses overlay panels.
    pub(in crate::ui) fn on_view_mouse_move(
        &mut self,
        event: &MouseMoveEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.interaction.is_some() && event.pressed_button != Some(MouseButton::Left) {
            self.finish_active_interaction(event.position, cx);
            return;
        }

        let vp = self.viewport_bounds.get();
        let local = Pt::new(
            f32::from(event.position.x - vp.origin.x),
            f32::from(event.position.y - vp.origin.y),
        );

        if self.update_zone_gesture(event.position) || self.update_marquee(local) {
            cx.notify();
            return;
        }

        match &mut self.interaction {
            Some(CanvasInteraction::Pan(drag)) => {
                let dx = f32::from(event.position.x - drag.start_window.x);
                let dy = f32::from(event.position.y - drag.start_window.y);
                if dx.abs() > 3.0 || dy.abs() > 3.0 {
                    drag.moved = true;
                    self.auto_fit = false;
                }
                self.camera.pan_x = drag.orig_pan_x + dx;
                self.camera.pan_y = drag.orig_pan_y + dy;
                cx.notify();
                return;
            }
            Some(CanvasInteraction::NodeDrag(drag)) => {
                let dx = f32::from(event.position.x - drag.start_window.x);
                let dy = f32::from(event.position.y - drag.start_window.y);
                if dx.abs() > 4.0 || dy.abs() > 4.0 {
                    drag.moved = true;
                }
                if drag.moved {
                    let z = self.camera.zoom.max(0.01);
                    drag.current_pos = Pt::new(
                        (drag.orig_pos.x + dx / z).round(),
                        (drag.orig_pos.y + dy / z).round(),
                    );
                    cx.notify();
                }
                return;
            }
            Some(CanvasInteraction::WireDraw(_)) => {
                self.drag_wire(local, cx);
                return;
            }
            Some(CanvasInteraction::CatalogDrag(drag)) => {
                let dx = f32::from(event.position.x - drag.start_window.x);
                let dy = f32::from(event.position.y - drag.start_window.y);
                if dx.abs() > 6.0 || dy.abs() > 6.0 {
                    drag.moved = true;
                }
                drag.cursor_window = event.position;
                if drag.moved {
                    cx.notify();
                }
                return;
            }
            Some(
                CanvasInteraction::ZoneDrag(_)
                | CanvasInteraction::ZoneResize(_)
                | CanvasInteraction::Marquee(_),
            ) => return,
            None => {}
        }

        // No wire is under the pointer while the block picker is open or the pointer is elsewhere.
        if self.picker_open || !vp.contains(&event.position) {
            if self.hovered_edge.is_some() {
                self.hovered_edge = None;
                cx.notify();
            }
            return;
        }

        // Keep hovered_edge sticky while cursor moves across its midpoint `+` / `×` buttons.
        if let Some((edge_id, action_rect)) = self.hovered_wire_actions_rect.borrow().as_ref()
            && action_rect.contains(local)
        {
            if self.hovered_edge.as_ref() != Some(edge_id) {
                self.hovered_edge = Some(edge_id.clone());
                cx.notify();
            }
            return;
        }

        // Two-stage hover hit-test against visible wires (AABB → Bezier distance),
        // skipping wires concealed underneath a visible node card.
        let over_node = self
            .node_hit_rects
            .borrow()
            .iter()
            .any(|r| r.contains(local));
        let threshold = (11.0 * self.camera.zoom).clamp(8.0, 15.0);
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

    pub(in crate::ui) fn on_view_mouse_up(
        &mut self,
        event: &MouseUpEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.finish_active_interaction(event.position, cx);
    }

    pub(super) fn finish_active_interaction(
        &mut self,
        window_pos: gpui::Point<Pixels>,
        cx: &mut Context<Self>,
    ) {
        let Some(interaction) = self.interaction.take() else {
            return;
        };
        match interaction {
            CanvasInteraction::Pan(drag) => {
                if !drag.moved {
                    let zone = self.selected_zone.take();
                    if self.inspector_open || zone.is_some() {
                        self.close_inspector_commit(cx);
                    }
                }
                cx.notify();
            }
            CanvasInteraction::NodeDrag(drag) => {
                if drag.moved && !drag.companions.is_empty() {
                    let (dx, dy) = (
                        drag.current_pos.x - drag.orig_pos.x,
                        drag.current_pos.y - drag.orig_pos.y,
                    );
                    let mut moves = vec![(drag.node_id, drag.current_pos)];
                    moves.extend(
                        drag.companions
                            .into_iter()
                            .map(|(id, orig)| (id, Pt::new(orig.x + dx, orig.y + dy))),
                    );
                    self.commit_nodes_move(moves, cx);
                } else if drag.moved {
                    self.commit_node_move(drag.node_id, drag.current_pos, cx);
                } else {
                    self.select_node(drag.node_id, true, cx);
                }
            }
            CanvasInteraction::WireDraw(wd) => {
                if let Some(target) = wd.snap_target {
                    self.connect_ports(wd.from_node, wd.from_port, target, cx);
                } else if let Some((_, reason)) = wd.invalid_target {
                    self.show_connect_reject_notice(reason, cx);
                } else {
                    cx.notify();
                }
            }
            CanvasInteraction::ZoneDrag(drag) => self.finish_zone_drag(drag, cx),
            CanvasInteraction::ZoneResize(resize) => self.finish_zone_resize(resize, cx),
            CanvasInteraction::Marquee(marquee) => self.finish_marquee(marquee, cx),
            CanvasInteraction::CatalogDrag(drag) => {
                if !drag.moved {
                    self.spawn_catalog_item(&drag.item_id, None, None, cx);
                } else {
                    let vp = self.viewport_bounds.get();
                    let local = Pt::new(
                        f32::from(window_pos.x - vp.origin.x),
                        f32::from(window_pos.y - vp.origin.y),
                    );
                    if vp.contains(&window_pos) {
                        let world = self.camera.screen_to_world(local);
                        let drop_pos = Pt::new(
                            (world.x - NODE_WIDTH * 0.5).round(),
                            (world.y - 48.0).round(),
                        );
                        self.spawn_catalog_item(&drag.item_id, Some(drop_pos), None, cx);
                    } else {
                        cx.notify();
                    }
                }
            }
        }
    }

    pub(super) fn on_canvas_wheel(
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
        self.auto_fit = false;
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

    pub(super) fn on_canvas_pinch(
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
        self.auto_fit = false;
        let factor = (1.0 + event.delta).clamp(0.5, 2.0);
        self.camera.zoom_around(cursor, self.camera.zoom * factor);
        cx.notify();
    }
}
