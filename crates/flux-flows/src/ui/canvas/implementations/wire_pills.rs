use flux_flow::EdgeId;
use gpui::prelude::*;
use gpui::{AnyElement, Context, Div, MouseButton, SharedString, Stateful, div, px};

use crate::ui::canvas::{PaintedWire, canvas_bg};
use crate::ui::editor::FlowsView;
use crate::view::geometry::Rect;
use flux_base::components as ui;
use flux_base::i18n::tr;
use flux_base::icons::{IconName, icon};
use flux_base::theme::UiColors;

/// Below this zoom the wires' labels are too small to read.
const LABEL_ZOOM: f32 = 0.45;
/// The size of a wire's two buttons together.
const CONTROLS_WIDTH: f32 = 54.;
const CONTROLS_HEIGHT: f32 = 26.;

impl FlowsView {
    /// The wires' labels, and the two buttons in the middle of the wire under the pointer.
    pub(super) fn render_wire_pills(
        &self,
        wires: Vec<PaintedWire>,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> (Vec<AnyElement>, Vec<AnyElement>) {
        let mut labels = Vec::new();
        let mut controls = Vec::new();
        let mut controls_place = None;
        for wire in wires {
            let mid = wire.cubic.midpoint();
            if wire.hovered {
                let place = Rect::from_xywh(
                    mid.x - CONTROLS_WIDTH / 2.,
                    mid.y - CONTROLS_HEIGHT / 2.,
                    CONTROLS_WIDTH,
                    CONTROLS_HEIGHT,
                );
                controls_place = Some((wire.edge_id.clone(), place.padded(12.)));
                controls.push(self.wire_controls(&wire.edge_id, place, ui, cx));
            }
            let Some(label) = wire.label else {
                continue;
            };
            if !wire.hovered && self.camera.zoom < LABEL_ZOOM {
                continue;
            }
            let font = (11. * self.camera.zoom).clamp(8., 14.);
            let above = if wire.hovered {
                CONTROLS_HEIGHT / 2. + 4.
            } else {
                -font
            };
            let label = div()
                .absolute()
                .left(px(mid.x - 90.))
                .w(px(180.))
                .top(px(mid.y - above - font * 1.8))
                .flex()
                .justify_center()
                .child(
                    div()
                        .px(px(6.))
                        .rounded(px(ui::RADIUS_XS))
                        .bg(canvas_bg(ui))
                        .text_size(px(font))
                        .line_height(px(font * 1.6))
                        .text_color(ui.text_muted)
                        .whitespace_nowrap()
                        .child(label),
                )
                .into_any_element();
            if wire.hovered {
                controls.push(flux_base::motion::inert(label).into_any_element());
            } else {
                labels.push(label);
            }
        }
        *self.hovered_wire_actions_rect.borrow_mut() = controls_place;
        (labels, controls)
    }

    fn wire_controls(
        &self,
        edge: &EdgeId,
        place: Rect,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (insert, delete) = (edge.clone(), edge.clone());
        div()
            .occlude()
            .absolute()
            .left(px(place.min_x))
            .top(px(place.min_y))
            .w(px(place.width()))
            .h(px(place.height()))
            .flex()
            .items_center()
            .justify_center()
            .gap(px(2.))
            .rounded(px(9.))
            .border_1()
            .border_color(ui.elevated_border)
            .bg(ui.elevated)
            .shadow(ui::popover_shadow(ui))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                wire_button(
                    "wire-insert",
                    edge,
                    IconName::Plus,
                    tr("Insert block into wire"),
                    ui,
                )
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.open_block_picker(Some(insert.clone()), window, cx);
                })),
            )
            .child(
                wire_button(
                    "wire-delete",
                    edge,
                    IconName::Close,
                    tr("Remove connection"),
                    ui,
                )
                .on_click(cx.listener(move |this, _, _, cx| this.remove_edge(delete.clone(), cx))),
            )
            .into_any_element()
    }
}

fn wire_button(
    id: &'static str,
    edge: &EdgeId,
    glyph: IconName,
    label: &'static str,
    ui: UiColors,
) -> Stateful<Div> {
    div()
        .id(SharedString::from(format!("{id}-{}", edge.0)))
        .w(px(24.))
        .h(px(22.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(7.))
        .cursor_pointer()
        .hover(move |style| style.bg(ui.hover))
        .tooltip(ui::tooltip(label, None))
        .child(icon(glyph, ui.text_soft).size(px(12.)))
}
