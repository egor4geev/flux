use std::rc::Rc;

use flux_flow::{Flow, Node, NodeKind};
use gpui::prelude::*;
use gpui::{
    AnyElement, BoxShadow, Context, Div, FontWeight, Hsla, MouseButton, MouseDownEvent,
    SharedString, canvas, div, point, px,
};

use crate::model::issues::FlowIssue;
use crate::service::LiveNodeState;
use crate::ui::canvas::{PlacedNode, canvas_bg, card_bg, node_kind_line, render_trace_pill};
use crate::ui::editor::{CanvasInteraction, FlowsView, ResolvedTrace};
use crate::view::geometry::{NODE_WIDTH, PORT_IN_Y, PORT_RADIUS};

use flux_base::icons::{IconName, icon};
use flux_base::theme::{Theme, UiColors};

/// Below this zoom a card shows its compact face: the icon and a large title over the same place
/// (the full card is still laid out, unseen, so that the ports stay where the wires end).
const COMPACT_ZOOM: f32 = 0.42;
/// The compact face has the same size at any zoom, to stay readable.
const COMPACT_PAD: f32 = 6.;
const COMPACT_TITLE_PX: f32 = 9.;
const COMPACT_TITLE_LINE: f32 = 12.;
const COMPACT_ICON_ZOOM: f32 = 0.5;

/// The card's border and the ring around it.
fn card_edge(
    view: &FlowsView,
    node: &Node,
    state: Option<&LiveNodeState>,
    flawed: bool,
    ui: UiColors,
) -> (Hsla, Option<(Hsla, f32)>) {
    if let Some(CanvasInteraction::WireDraw(draw)) = &view.interaction {
        if draw.snap_target.as_ref() == Some(&node.id) {
            return (ui.success, Some((UiColors::tint(ui.success, 0.24), 3.)));
        }
        if draw
            .invalid_target
            .as_ref()
            .is_some_and(|(id, _)| id == &node.id)
        {
            return (ui.error, Some((UiColors::tint(ui.error, 0.24), 3.)));
        }
    }
    let selected = view.is_node_selected(&node.id);
    match state {
        Some(LiveNodeState::Running) => (ui.accent, Some((UiColors::tint(ui.accent, 0.24), 3.))),
        _ if selected => (ui.accent, Some((ui.accent, 1.))),
        Some(LiveNodeState::WaitingApproval | LiveNodeState::Paused) => (ui.amber, None),
        Some(LiveNodeState::Rejected | LiveNodeState::Failed) => (ui.error, None),
        _ if flawed => (UiColors::tint(ui.amber, 0.60), None),
        _ => (UiColors::tint(ui.foreground, 0.14), None),
    }
}

impl FlowsView {
    /// A block's card. Everything in it scales with the zoom, so it takes the same room in the
    /// flow at any of them.
    pub(super) fn render_node_card(
        &self,
        flow: &Flow,
        placed: &PlacedNode,
        trace: Option<&ResolvedTrace>,
        issue: Option<&FlowIssue>,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let zoom = self.camera.zoom;
        let node = placed.node;
        let badge = trace.and_then(|trace| trace.nodes.get(&node.id));
        let off_path = badge.is_none() && trace.is_some_and(|trace| !trace.nodes.is_empty());
        let (border, ring) = card_edge(
            self,
            node,
            badge.map(|badge| &badge.state),
            issue.is_some(),
            ui,
        );
        let compact = zoom < COMPACT_ZOOM;
        let dragged = matches!(
            &self.interaction,
            Some(CanvasInteraction::NodeDrag(drag)) if drag.node_id == node.id && drag.moved
        );
        let quiet_border = ring.is_none() && badge.is_none() && issue.is_none();
        let body = div()
            .flex()
            .flex_col()
            .when(compact, |body| body.invisible())
            .child(self.node_head(flow, node, trace, zoom, ui, cx))
            .when(!node.description.is_empty(), |body| {
                body.child(node_about(&node.description, zoom, ui))
            })
            .children(self.render_node_extra_widget(flow, node, trace, zoom, ui, cx))
            .children(self.render_node_chips(flow, node, zoom, ui, cx))
            .children(issue.map(|issue| node_issue(&issue.text(), zoom, ui)));
        let card = div()
            .id("card")
            .relative()
            .w_full()
            .px(px(11. * zoom))
            .pt(px(10. * zoom))
            .rounded(px(12. * zoom))
            .bg(card_bg(ui))
            .border_1()
            .border_color(border)
            .when(quiet_border, |card| {
                card.hover(move |style| style.border_color(UiColors::tint(ui.foreground, 0.26)))
            })
            .shadow(card_shadows(ring, zoom, ui))
            .child(self.height_tracker(node))
            .child(body)
            .child(self.node_footer(placed, zoom, compact, ui, cx))
            .children(compact.then(|| self.compact_face(placed, trace, ui, cx)));

        let (dragged_id, pos) = (node.id.clone(), placed.pos);
        div()
            .id(SharedString::from(format!("canvas-node-{}", node.id.0)))
            .absolute()
            .left(px(placed.screen.min_x))
            .top(px(placed.screen.min_y))
            .w(px(NODE_WIDTH * zoom))
            .map(|card| {
                if dragged {
                    card.cursor_grabbing()
                } else {
                    card.cursor_pointer()
                }
            })
            .when(off_path, |card| card.opacity(0.5))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    this.on_node_mouse_down(dragged_id.clone(), pos, event, window, cx);
                }),
            )
            .child(card)
            .when(!matches!(node.kind, NodeKind::Trigger(_)), |card| {
                card.child(input_dot(zoom, ui))
            })
            .children(badge.map(|badge| render_trace_pill(badge, zoom, ui)))
            .into_any_element()
    }

    /// Reads the card's real height after the layout: the wires start from its lower part.
    fn height_tracker(&self, node: &Node) -> impl IntoElement + use<> {
        let heights = Rc::clone(&self.measured_heights);
        let id = node.id.clone();
        let zoom = self.camera.zoom.max(0.01);
        canvas(
            move |bounds, window, _| {
                // The tracker fills the card inside its border.
                let height = (f32::from(bounds.size.height) + 2.) / zoom;
                if !height.is_finite() || height < 40. {
                    return;
                }
                let mut heights = heights.borrow_mut();
                if heights
                    .get(&id)
                    .is_none_or(|known| (known - height).abs() > 1.5)
                {
                    heights.insert(id.clone(), height);
                    window.refresh();
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .inset_0()
    }

    fn node_head(
        &self,
        flow: &Flow,
        node: &Node,
        trace: Option<&ResolvedTrace>,
        zoom: f32,
        ui: UiColors,
        cx: &Context<Self>,
    ) -> Div {
        let listening =
            matches!(node.kind, NodeKind::Trigger(_)) && flow.enabled && !self.is_stopped(cx);
        div()
            .relative()
            .flex()
            .items_center()
            .gap(px(9. * zoom))
            .child(self.node_tile(node, trace, zoom, cx))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .truncate()
                            .text_size(px(11. * zoom))
                            .line_height(px(14. * zoom))
                            .text_color(ui.text_muted)
                            .child(node_kind_line(&node.kind, trace, cx)),
                    )
                    .child(
                        div()
                            .text_size(px(13. * zoom))
                            .line_height(px(17. * zoom))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(ui.foreground)
                            .text_ellipsis()
                            .line_clamp(2)
                            .child(node.title.clone()),
                    ),
            )
            .when(listening, |head| {
                head.child(
                    div()
                        .absolute()
                        .top_0()
                        .right_0()
                        .size(px(8. * zoom))
                        .rounded_full()
                        .bg(ui.success),
                )
            })
    }

    fn compact_face(
        &self,
        placed: &PlacedNode,
        trace: Option<&ResolvedTrace>,
        ui: UiColors,
        cx: &Context<Self>,
    ) -> Div {
        let tile = 28. * COMPACT_ICON_ZOOM;
        let room = placed.screen.height() - COMPACT_PAD * 2. - tile - 3.;
        let lines = (room / COMPACT_TITLE_LINE).floor().clamp(1., 4.) as usize;
        div()
            .absolute()
            .inset_0()
            .pl(px(COMPACT_PAD))
            .pr(px(COMPACT_PAD))
            .py(px(COMPACT_PAD))
            .overflow_hidden()
            .flex()
            .flex_col()
            .gap(px(3.))
            .child(self.node_tile(placed.node, trace, COMPACT_ICON_ZOOM, cx))
            .child(
                div()
                    .text_size(px(COMPACT_TITLE_PX))
                    .line_height(px(COMPACT_TITLE_LINE))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(ui.foreground)
                    .text_ellipsis()
                    .line_clamp(lines)
                    .child(placed.node.title.clone()),
            )
    }

    /// The block's icon on a tile of its kind's color.
    fn node_tile(
        &self,
        node: &Node,
        trace: Option<&ResolvedTrace>,
        zoom: f32,
        cx: &Context<Self>,
    ) -> Div {
        crate::ui::canvas::node_tile(
            &node.kind,
            trace.and_then(|trace| trace.selected_agent.as_deref()),
            (28. * zoom, 16. * zoom, 8. * zoom),
            Theme::ui(cx),
            cx,
        )
    }
}

fn node_about(text: &str, zoom: f32, ui: UiColors) -> Div {
    div()
        .my(px(8. * zoom))
        .text_size(px(11.5 * zoom))
        .line_height(px(16. * zoom))
        .text_color(ui.text_muted)
        .text_ellipsis()
        .line_clamp(2)
        .child(text.to_string())
}

fn node_issue(text: &str, zoom: f32, ui: UiColors) -> Div {
    div()
        .mt(px(8. * zoom))
        .flex()
        .items_center()
        .gap(px(5. * zoom))
        .text_size(px(11.5 * zoom))
        .line_height(px(15. * zoom))
        .text_color(ui.amber)
        .child(
            icon(IconName::Warning, ui.amber)
                .size(px(12. * zoom))
                .flex_none(),
        )
        .child(div().flex_1().min_w_0().child(text.to_string()))
}

fn card_shadows(ring: Option<(Hsla, f32)>, zoom: f32, ui: UiColors) -> Vec<BoxShadow> {
    let shadow = |color: Hsla, down: f32, blur: f32, spread: f32| BoxShadow {
        color,
        offset: point(px(0.), px(down)),
        blur_radius: px(blur),
        spread_radius: px(spread),
    };
    let ring = ring.map(|(color, width)| shadow(color, 0., 0., width));
    ring.into_iter()
        .chain([shadow(
            UiColors::tint(ui.shadow, 0.08),
            2. * zoom,
            8. * zoom,
            0.,
        )])
        .collect()
}

/// A port's dot, `color` around the canvas.
pub(super) fn port_dot(color: Hsla, zoom: f32, ui: UiColors) -> Div {
    div()
        .flex_none()
        .size(px((PORT_RADIUS * 2. * zoom).max(6.)))
        .rounded_full()
        .bg(canvas_bg(ui))
        .border(px((2. * zoom).clamp(1., 3.)))
        .border_color(color)
}

fn input_dot(zoom: f32, ui: UiColors) -> Div {
    let size = (PORT_RADIUS * 2. * zoom).max(6.);
    port_dot(ui.text_muted, zoom, ui)
        .absolute()
        .left(px(-size / 2.))
        .top(px(PORT_IN_Y * zoom - size / 2.))
}
