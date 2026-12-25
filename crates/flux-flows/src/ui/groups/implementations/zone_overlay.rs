use gpui::prelude::*;
use gpui::{
    AnyElement, Context, CursorStyle, FontWeight, MouseButton, MouseDownEvent, SharedString, div,
    px,
};

use crate::model::groups::zone_title_metrics;
use crate::ui::canvas::{PaintedZone, mix_opaque};
use crate::ui::editor::{CanvasInteraction, FlowsView};
use flux_base::theme::UiColors;

impl FlowsView {
    /// A group's parts that take the mouse, over its painted frame: the title strip (select, drag,
    /// rename by a double click, the menu) and the corner that resizes it.
    pub(in crate::ui) fn render_zone_overlay(
        &self,
        zone: PaintedZone,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        vec![self.zone_strip(&zone, ui, cx), self.zone_corner(&zone, cx)]
    }

    fn zone_strip(&self, zone: &PaintedZone, ui: UiColors, cx: &mut Context<Self>) -> AnyElement {
        let zoom = self.camera.zoom;
        let (font, height) = zone_title_metrics(zoom);
        let renaming = self.renaming_zone.as_ref() == Some(&zone.id);
        let dragging = matches!(
            &self.interaction,
            Some(CanvasInteraction::ZoneDrag(drag)) if drag.zone_id == zone.id && drag.moved
        );
        let title = if renaming {
            div()
                .key_context("FlowsZoneRename")
                .w(px(220.))
                .child(self.zone_title_input.clone())
        } else {
            div()
                .min_w_0()
                .truncate()
                .text_size(px(font))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(mix_opaque(ui.foreground, zone.color, 0.72))
                .child(zone.title.clone())
        };
        let (pressed, menu) = (zone.id.clone(), zone.id.clone());
        div()
            .id(SharedString::from(format!("zone-title-{}", zone.id)))
            .absolute()
            .left(px(zone.title_left))
            .top(px(zone.rect.min_y))
            .w(px(zone.rect.max_x - zone.title_left))
            .h(px(height))
            .px(px(14. * zoom))
            .flex()
            .items_center()
            .when(dragging, |strip| strip.cursor_grabbing())
            .when(!dragging && !renaming, |strip| strip.cursor_grab())
            .child(title)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    this.on_zone_title_mouse_down(pressed.clone(), event, window, cx);
                }),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    this.open_zone_menu(menu.clone(), event.position, window, cx);
                }),
            )
            .into_any_element()
    }

    fn zone_corner(&self, zone: &PaintedZone, cx: &mut Context<Self>) -> AnyElement {
        let id = zone.id.clone();
        let size = (zone.world.width(), zone.world.height());
        div()
            .id(SharedString::from(format!("zone-resize-{}", zone.id)))
            .absolute()
            .left(px(zone.rect.max_x - 16.))
            .top(px(zone.rect.max_y - 16.))
            .size(px(16.))
            .flex()
            .items_start()
            .justify_start()
            .cursor(CursorStyle::ResizeUpLeftDownRight)
            .opacity(if zone.selected { 1. } else { 0. })
            .hover(|corner| corner.opacity(1.))
            .child(
                div()
                    .size(px(8.))
                    .border_r_2()
                    .border_b_2()
                    .rounded_br(px(4.))
                    .border_color(zone.color),
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    this.on_zone_resize_mouse_down(id.clone(), size, event, window, cx);
                }),
            )
            .into_any_element()
    }
}
