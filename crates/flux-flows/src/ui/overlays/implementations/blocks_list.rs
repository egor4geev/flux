use gpui::prelude::*;
use gpui::{
    AnyElement, Context, Div, FontWeight, IntoElement, MouseButton, MouseDownEvent, SharedString,
    Stateful, div, px,
};

use crate::ui::editor::{CanvasInteraction, CatalogDrag, FlowsView};
use crate::ui::overlays::implementations::panels::{list_note, list_section};
use crate::view::catalog::CatalogItem;
use flux_base::components as ui;
use flux_base::i18n::tr;
use flux_base::icons::icon;
use flux_base::motion;
use flux_base::theme::{self, UiColors};

/// The colored square with a block's icon.
pub(in crate::ui) fn block_tile(item: &CatalogItem, size: f32, glyph: f32) -> Div {
    div()
        .flex_none()
        .size(px(size))
        .rounded(px(7.))
        .bg(UiColors::tint(item.color, 0.13))
        .flex()
        .items_center()
        .justify_center()
        .child(icon(item.icon, item.color).size(px(glyph)))
}

/// Whether the block answers a lowercase search.
pub(super) fn block_matches(item: &CatalogItem, group: &str, query: &str) -> bool {
    query.is_empty()
        || [
            item.title.as_str(),
            item.subtitle.as_str(),
            item.source.as_str(),
            group,
        ]
        .iter()
        .any(|text| text.to_lowercase().contains(query))
}

impl FlowsView {
    /// The «Blocks» tab: everything a flow is made of; a row is clicked or dragged onto the canvas.
    pub(super) fn render_blocks_catalog(
        &self,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let query = self.blocks_search_input.read(cx).text().to_lowercase();
        let mut found: Vec<AnyElement> = Vec::new();
        for (group, items) in self.catalog_groups(ui, cx) {
            let rows: Vec<AnyElement> = items
                .into_iter()
                .filter(|item| block_matches(item, &group, &query))
                .map(|item| self.catalog_row(item, ui, cx))
                .collect();
            if !rows.is_empty() {
                found.push(list_section(group, ui).into_any_element());
                found.extend(rows);
            }
        }
        div()
            .id("flows-blocks-catalog")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .px(px(8.))
            .pb(px(10.))
            .child(
                div()
                    .pt(px(2.))
                    .flex()
                    .flex_col()
                    .child(self.blocks_search_input.clone()),
            )
            .child(list_note(tr("Drag onto canvas or click to add"), ui).text_size(px(11.5)))
            .when(found.is_empty(), |list| {
                list.child(list_note(tr("No matching blocks."), ui))
            })
            .children(found)
    }

    fn catalog_row(&self, item: CatalogItem, ui: UiColors, cx: &mut Context<Self>) -> AnyElement {
        let tile = block_tile(&item, 24., 14.);
        let title = item.title.clone();
        div()
            .id(SharedString::from(format!("catalog-block-{}", item.id)))
            .h(px(34.))
            .px(px(6.))
            .flex()
            .items_center()
            .gap(px(9.))
            .rounded(px(ui::RADIUS_SM))
            .cursor_grab()
            .hover(move |style| style.bg(ui.hover))
            .tooltip(ui::tooltip(item.subtitle.clone(), None))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    window.focus(&this.focus_handle);
                    this.interaction = Some(CanvasInteraction::CatalogDrag(CatalogDrag {
                        item_id: item.id.clone(),
                        title: item.title.clone(),
                        source: item.source.clone(),
                        icon: item.icon,
                        color: item.color,
                        start_window: event.position,
                        cursor_window: event.position,
                        moved: false,
                    }));
                    cx.notify();
                }),
            )
            .child(tile)
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .text_size(px(theme::TEXT_MD))
                    .text_color(ui.foreground)
                    .child(title),
            )
            .into_any_element()
    }

    /// Floating drag preview following the cursor while dragging a block from the sidebar onto
    /// the canvas.
    pub(in crate::ui) fn render_catalog_drag_ghost(&self, ui: UiColors) -> Option<AnyElement> {
        let Some(CanvasInteraction::CatalogDrag(drag)) = &self.interaction else {
            return None;
        };
        if !drag.moved {
            return None;
        }
        let root = self.root_bounds.get();
        let x = f32::from(drag.cursor_window.x - root.origin.x) - 88.0;
        let y = f32::from(drag.cursor_window.y - root.origin.y) - 18.0;
        Some(
            motion::inert(
                div()
                    .absolute()
                    .left(px(x))
                    .top(px(y))
                    .px_3()
                    .py_1p5()
                    .rounded(px(10.))
                    .bg(ui.elevated)
                    .border_1()
                    .border_color(ui.accent)
                    .shadow(ui::popover_shadow(ui))
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(icon(drag.icon, drag.color).size(px(14.)))
                    .child(
                        div()
                            .text_size(px(theme::TEXT_SM))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(ui.foreground)
                            .whitespace_nowrap()
                            .child(drag.title.clone()),
                    )
                    .child(ui::badge(drag.source.clone(), ui.text_muted)),
            )
            .into_any_element(),
        )
    }
}
