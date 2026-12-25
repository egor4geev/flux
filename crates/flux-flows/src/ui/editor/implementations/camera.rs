use flux_flow::{Flow, NodeId};
use gpui::{Context, Window, px};

use crate::ui::editor::FlowsView;
use crate::view::geometry::{
    CanvasCamera, NODE_WIDTH, Pt, Rect, ViewportInsets, ZOOM_STEP, flow_content_bounds,
};
use flux_base::agent_registry;

/// The room around a fitted flow: the dock lies over the canvas' bottom.
const FIT_INSETS: ViewportInsets = ViewportInsets {
    left: 24.,
    right: 24.,
    top: 20.,
    bottom: 72.,
};
/// The frames the canvas takes to get its size once the right island stands still.
const SETTLE_FRAMES: u8 = 3;

impl FlowsView {
    pub(super) fn viewport_center(&self) -> Pt {
        let vp = self.viewport_bounds.get();
        let w = f32::from(vp.size.width);
        let h = f32::from(vp.size.height);
        Pt::new(
            if w > 1.0 { w * 0.5 } else { 300.0 },
            if h > 1.0 { h * 0.5 } else { 200.0 },
        )
    }

    pub(in crate::ui) fn zoom_step(&mut self, zoom_in: bool, cx: &mut Context<Self>) {
        let center = self.viewport_center();
        let next = if zoom_in {
            self.camera.zoom * ZOOM_STEP
        } else {
            self.camera.zoom / ZOOM_STEP
        };
        self.auto_fit = false;
        self.camera.zoom_around(center, next);
        cx.notify();
    }

    pub(in crate::ui) fn reset_zoom_100(&mut self, cx: &mut Context<Self>) {
        let center = self.viewport_center();
        self.auto_fit = false;
        self.camera.zoom_around(center, 1.0);
        cx.notify();
    }

    pub(in crate::ui) fn fit_view(&mut self, cx: &mut Context<Self>) {
        match self.current_flow(cx) {
            Some(flow) => self.fit_flow(&flow, cx),
            None => self.camera = CanvasCamera::default(),
        }
        cx.notify();
    }

    fn fit_flow(&mut self, flow: &Flow, cx: &mut Context<Self>) {
        let canvas = self.viewport_bounds.get().size;
        if canvas.width <= px(1.) || canvas.height <= px(1.) {
            self.needs_fit = true;
            return;
        }
        let agents = agent_registry::enabled_factories(cx).len().max(1);
        let content = flow_content_bounds(flow, &self.measured_heights.borrow(), agents);
        self.camera.fit_bounds(
            content,
            f32::from(canvas.width),
            f32::from(canvas.height),
            FIT_INSETS,
        );
        self.needs_fit = false;
        self.auto_fit = true;
        self.fit_beside_right |= self.right_panel_open();
    }

    /// Before each frame: fits the flow when it was asked to, keeps a fitted one in sight as the
    /// canvas changes its size, and brings the block whose settings opened out from under the
    /// right island. A block's settings move nothing else: the block under the pointer stays.
    pub(super) fn settle_camera(
        &mut self,
        flow: Option<&Flow>,
        right_open: bool,
        right_share: f32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.seen_right != right_share {
            self.seen_right = right_share;
            self.right_settling = SETTLE_FRAMES;
        } else {
            self.right_settling = self.right_settling.saturating_sub(1);
        }
        if !right_open {
            self.reveal = None;
        }
        if self.right_settling > 0 {
            window.request_animation_frame();
        }
        let canvas = self.viewport_bounds.get().size;
        let resized = self.seen_canvas != canvas;
        self.seen_canvas = canvas;
        let Some(flow) = flow else {
            return;
        };
        let follows = if right_open {
            self.builder_visible() || self.nothing_selected()
        } else {
            self.fit_beside_right
        };
        let refit = resized && self.auto_fit && (self.right_settling == 0 || follows);
        if right_share == 0. {
            self.fit_beside_right = false;
        }
        if self.needs_fit || refit {
            self.fit_flow(flow, cx);
            return;
        }
        if right_share == 1. && (resized || self.right_settling == 0) {
            if let Some(node) = self.reveal.clone() {
                self.reveal_node(flow, &node, cx);
            }
            if self.right_settling == 0 {
                self.reveal = None;
            }
        }
    }

    fn nothing_selected(&self) -> bool {
        self.selected_node.is_none()
            && self.selected_zone.is_none()
            && self.multi_selection.is_empty()
    }

    /// Moves the canvas by as little as shows the whole block.
    fn reveal_node(&mut self, flow: &Flow, id: &NodeId, cx: &Context<Self>) {
        let Some(node) = flow.node(id) else {
            return;
        };
        let layout = self.panel_layout(cx);
        let covered = if layout.right_over {
            layout.right_width
        } else {
            0.
        };
        let height = self
            .measured_heights
            .borrow()
            .get(id)
            .copied()
            .unwrap_or(170.);
        let block = self.camera.world_rect_to_screen(Rect::from_xywh(
            node.position.x,
            node.position.y,
            NODE_WIDTH,
            height,
        ));
        let canvas = self.viewport_bounds.get().size;
        let shift = self.camera.shift_into(
            block,
            f32::from(canvas.width) - covered,
            f32::from(canvas.height) - 58.,
        );
        if shift != Pt::new(0., 0.) {
            self.fit_beside_right = true;
            self.camera.pan_x += shift.x;
            self.camera.pan_y += shift.y;
        }
    }
}
