use gpui::prelude::*;
use gpui::{AnyElement, Context, Div, MouseButton, SharedString, div, px};

use crate::ui::canvas::node_card::port_dot;
use crate::ui::canvas::stage::output_world;
use crate::ui::canvas::{PlacedNode, port_tone_color};
use crate::ui::editor::{FlowsView, port_label_for_node};
use crate::view::geometry::{
    OutputPortSpec, PORT_BOTTOM_PAD, PORT_ROW_GAP, PORT_ROW_H, PORT_TOP_PAD,
};
use flux_base::components as ui;
use flux_base::i18n::tr;
use flux_base::theme::UiColors;

impl FlowsView {
    /// The card's lower part: the outputs, one under another at its right edge.
    pub(super) fn node_footer(
        &self,
        placed: &PlacedNode,
        zoom: f32,
        compact: bool,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> Div {
        if placed.ports.is_empty() {
            return div().h(px(PORT_BOTTOM_PAD * zoom));
        }
        let rows: Vec<AnyElement> = placed
            .ports
            .iter()
            .map(|port| self.output_row(placed, port, zoom, compact, ui, cx))
            .collect();
        div()
            .mt(px(9. * zoom))
            .pt(px(PORT_TOP_PAD * zoom))
            .pb(px(PORT_BOTTOM_PAD * zoom))
            .border_t_1()
            .border_color(if compact {
                gpui::transparent_black()
            } else {
                ui.divider
            })
            .flex()
            .flex_col()
            .gap(px(PORT_ROW_GAP * zoom))
            .children(rows)
    }

    /// An output: its name and the dot a wire is drawn from.
    fn output_row(
        &self,
        placed: &PlacedNode,
        port: &OutputPortSpec,
        zoom: f32,
        compact: bool,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let color = port_tone_color(port.tone, ui);
        let start = output_world(placed, &port.id);
        let (node_id, port_id) = (placed.node.id.clone(), port.id.clone());
        // The place to press is larger than the dot; the row ends where the card's padding does.
        let press = (21. * zoom).max(18.);
        let dot = div()
            .id(SharedString::from(format!(
                "port-out-{}-{}",
                node_id.0, port_id
            )))
            .absolute()
            .right(px(-(11. * zoom + 1. + press / 2.)))
            .top(px((PORT_ROW_H * zoom - press) / 2.))
            .size(px(press))
            .flex()
            .items_center()
            .justify_center()
            .cursor_crosshair()
            .tooltip(ui::tooltip(tr("Drag to connect"), None))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, window, cx| {
                    cx.stop_propagation();
                    window.focus(&this.focus_handle);
                    this.start_wire_draw(node_id.clone(), port_id.clone(), start, cx);
                }),
            )
            .child(port_dot(color, zoom, ui));
        div()
            .relative()
            .h(px(PORT_ROW_H * zoom))
            .pr(px(4. * zoom))
            .flex()
            .items_center()
            .justify_end()
            .text_size(px(11. * zoom))
            .text_color(ui.text_muted)
            .child(
                div()
                    .when(compact, |label| label.invisible())
                    .child(port_label_for_node(&placed.node.kind, &port.id)),
            )
            .child(dot)
            .into_any_element()
    }
}
