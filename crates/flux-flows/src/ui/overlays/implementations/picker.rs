use gpui::prelude::*;
use gpui::{AnyElement, Context, Div, MouseButton, SharedString, div, px, relative};

use crate::ui::editor::FlowsView;
use crate::ui::overlays::implementations::blocks_list::{block_matches, block_tile};
use crate::ui::overlays::implementations::panels::{list_note, list_section};
use crate::view::catalog::CatalogItem;
use flux_base::components as ui;
use flux_base::i18n::tr;
use flux_base::theme::UiColors;

impl FlowsView {
    /// The list of blocks over the dock («+ Block», «+» on a wire): typed into, chosen with the
    /// arrows and Enter.
    pub(in crate::ui) fn render_block_picker(
        &self,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if !self.picker_open {
            return None;
        }
        let inserting = self.picker_insert_edge.is_some();
        let query = self.picker_search_input.read(cx).text().to_lowercase();
        let count = self.filtered_picker_ids(cx).len();
        let selected = self.picker_selected.min(count.saturating_sub(1));
        // Direct children of the scrolled list: the chosen one is brought into sight by index.
        let mut rows: Vec<AnyElement> = Vec::new();
        let mut selected_row = None;
        let mut index = 0;
        for (group, items) in self.catalog_groups(ui, cx) {
            let mut head = Some(list_section(group.clone(), ui).pt(px(9.)));
            for item in items {
                if (inserting && item.is_trigger) || !block_matches(&item, &group, &query) {
                    continue;
                }
                rows.extend(head.take().map(IntoElement::into_any_element));
                if index == selected {
                    selected_row = Some(rows.len());
                }
                rows.push(self.picker_row(item, index == selected, ui, cx));
                index += 1;
            }
        }
        if self.picker_needs_scroll.take()
            && let Some(row) = selected_row
        {
            self.picker_scroll_handle.scroll_to_item(row);
        }
        Some(
            div()
                .absolute()
                .inset_0()
                .pt(px(12.))
                .pb(px(62.))
                .px(px(10.))
                .flex()
                .items_end()
                .justify_center()
                .child(self.picker_card(rows, inserting, ui, cx))
                .into_any_element(),
        )
    }

    fn picker_card(
        &self,
        rows: Vec<AnyElement>,
        inserting: bool,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        ui::popover(ui)
            .id("flows-block-picker")
            .occlude()
            .w(px(340.))
            .max_w_full()
            .max_h(relative(1.))
            .flex()
            .flex_col()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_scroll_wheel(|_, _, cx| cx.stop_propagation())
            .on_mouse_down_out(
                cx.listener(|this, _, window, cx| this.close_block_picker(window, cx)),
            )
            .child(
                div()
                    .flex_none()
                    .p(px(8.))
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .border_b_1()
                    .border_color(ui.divider)
                    .when(inserting, |head| {
                        head.child(
                            div()
                                .px(px(3.))
                                .text_size(px(11.5))
                                .text_color(ui.text_muted)
                                .child(tr("Insert into wire")),
                        )
                    })
                    .child(self.picker_search_input.clone()),
            )
            .child(
                div()
                    .id("flows-block-picker-list")
                    .min_h_0()
                    .max_h(px(410.))
                    .overflow_y_scroll()
                    .track_scroll(&self.picker_scroll_handle)
                    .p(px(5.))
                    .flex()
                    .flex_col()
                    .when(rows.is_empty(), |list| {
                        list.child(list_note(tr("No matching blocks."), ui))
                    })
                    .children(rows),
            )
            .into_any_element()
    }

    fn picker_row(
        &self,
        item: CatalogItem,
        selected: bool,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let id = item.id.clone();
        div()
            .id(SharedString::from(format!("picker-item-{}", item.id)))
            .flex_none()
            .h(px(42.))
            .px(px(8.))
            .flex()
            .items_center()
            .gap(px(9.))
            .rounded(px(ui::RADIUS_SM))
            .cursor_pointer()
            .when(selected, |row| row.bg(ui.list_selected))
            .when(!selected, |row| row.hover(move |style| style.bg(ui.hover)))
            .tooltip(ui::tooltip(item.source.clone(), None))
            .child(block_tile(&item, 26., 15.))
            .child(two_lines(item.title.clone(), item.subtitle.clone(), ui))
            .on_click(cx.listener(move |this, _, window, cx| {
                cx.stop_propagation();
                let edge = this.picker_insert_edge.take();
                this.close_block_picker(window, cx);
                this.spawn_catalog_item(&id, None, edge, cx);
            }))
            .into_any_element()
    }
}

/// A title and, smaller, what it is about.
fn two_lines(title: String, about: String, ui: UiColors) -> Div {
    div()
        .flex_1()
        .min_w_0()
        .child(div().truncate().text_size(px(13.)).child(title))
        .child(
            div()
                .truncate()
                .text_size(px(11.5))
                .text_color(ui.text_muted)
                .child(about),
        )
}
