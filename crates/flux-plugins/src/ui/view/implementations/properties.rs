use flux_plugin::api::events::UiEvent;
use flux_plugin::api::ui::{Element, ElementKind, Look, Property};

use gpui::prelude::*;
use gpui::{AnyElement, ClickEvent, Context, ElementId, SharedString, TextRun, Window, div, px};

use crate::base::components::RADIUS_SM;
use crate::base::icons::{IconName, icon};
use crate::base::theme::Theme;
use crate::model::view::{PROPERTY_LABEL_MIN_WIDTH, label_column_width, single_line};
use crate::ui::view::{
    CHEVRON_SIZE, CONTENT_INSET, PAGE_SIDE, Parent, PluginView, ROW_INSET, TEXT_SIZE, cut_spans,
    cut_to, styled,
};

/// A property's row (API 0.3): its least height, the vertical padding, the gap between the
/// label's column and the value, and between rows.
const PROPERTY_ROW_HEIGHT: f32 = 28.;

const PROPERTY_PADDING_Y: f32 = 4.;

const PROPERTY_COLUMN_GAP: f32 = 12.;

const PROPERTY_ROW_GAP: f32 = 1.;

impl PluginView {
    /// The labels' column of every properties list (API 0.3) — the longest label as the UI font
    /// draws it, within `PROPERTY_LABEL_SHARE` of the content's width (the island's before the
    /// first frame) — and every label and value cut to its column with "…".
    pub(in crate::ui::view) fn measure_properties(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.label_widths.clear();
        self.property_texts.clear();
        let Some(view) = &self.view else {
            return;
        };
        let width = self
            .content_bounds
            .get()
            .map(|area| f32::from(area.size.width))
            .unwrap_or(self.width.get());
        // The list's rows are inset from the content's edges, and their text from the rows'; on a
        // page they line up with its other texts.
        let island = width - 2. * CONTENT_INSET;
        let page = self.page_room(&view.elements, width);
        let font = window.text_style().font();
        let mut wrapper = cx.text_system().line_wrapper(font.clone(), px(TEXT_SIZE));
        let measure = |text: &str| {
            let run = TextRun {
                len: text.len(),
                font: font.clone(),
                color: gpui::black(),
                background_color: None,
                underline: None,
                strikethrough: None,
            };
            let text: SharedString = text.to_string().into();
            let shaped = window
                .text_system()
                .shape_line(text, px(TEXT_SIZE), &[run], None);
            f32::from(shaped.width)
        };
        for (index, element) in view.elements.iter().enumerate() {
            let ElementKind::Properties(properties) = &element.kind else {
                continue;
            };
            let room = page.filter(|_| self.natural(index)).unwrap_or(island);
            let labels: Vec<String> = properties
                .iter()
                .map(|property| single_line(&property.label))
                .collect();
            let widths: Vec<f32> = labels.iter().map(|label| measure(label)).collect();
            let column = label_column_width(&widths, room);
            self.label_widths.insert(element.id.clone(), column);
            for ((property, label), label_width) in properties.iter().zip(labels).zip(widths) {
                let label = if label_width > column {
                    cut_to(&mut wrapper, &font, &label, column)
                } else {
                    label
                };
                let chevron = if property.editable {
                    CHEVRON_SIZE + 4.
                } else {
                    0.
                };
                let value_room = room - column - PROPERTY_COLUMN_GAP - chevron;
                let value = cut_spans(&mut wrapper, &font, &property.value, value_room);
                self.property_texts
                    .insert(format!("{}/{}", element.id, property.id), (label, value));
            }
        }
    }

    /// A properties list (API 0.3): the labels in one dim column, the values beside them — an
    /// editable one with a chevron under the pointer, the whole row answering the mouse; a click is
    /// `activated(property)`. Each value's bounds are kept as `<list>/<property>` for a picker
    /// opened under it.
    pub(in crate::ui::view) fn render_properties(
        &self,
        id: &str,
        properties: &[Property],
        parent: Parent,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let group: SharedString = format!("plugin-properties-{id}").into();
        let label_width = self
            .label_widths
            .get(id)
            .copied()
            .unwrap_or(PROPERTY_LABEL_MIN_WIDTH);
        let rows: Vec<AnyElement> = properties
            .iter()
            .map(|property| self.render_property(id, property, &group, label_width, cx))
            .collect();
        div()
            // The rows' backdrops go past a page's texts, which their own line up with.
            .map(|list| match parent.insets() {
                true => list.w_full().px(px(ROW_INSET)),
                false => list.mx(px(ROW_INSET - CONTENT_INSET)),
            })
            .flex()
            .flex_col()
            .gap(px(PROPERTY_ROW_GAP))
            .text_size(px(TEXT_SIZE))
            .children(rows)
            .into_any_element()
    }

    /// A line of the list `id`: the label, the value, the chevron.
    fn render_property(
        &self,
        id: &str,
        property: &Property,
        group: &SharedString,
        label_width: f32,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let ui = Theme::ui(cx);
        let (label, spans) = self
            .property_texts
            .get(&format!("{id}/{}", property.id))
            .cloned()
            .unwrap_or_else(|| (single_line(&property.label), property.value.clone()));
        let value = if spans.iter().all(|span| span.text.trim().is_empty()) {
            div().text_color(ui.dim).child("—").into_any_element()
        } else {
            // One line, cut with "…" by `measure_properties`, as a properties panel's.
            div()
                .min_w_0()
                .overflow_hidden()
                .whitespace_nowrap()
                .child(styled(&spans, ui, false, true))
                .into_any_element()
        };
        // Where the value was drawn: a picker the plugin opens for this property stands under
        // it ("<list>/<property>").
        let (bounds, key) = (self.element_bounds.clone(), format!("{id}/{}", property.id));
        let hovered: SharedString = format!("{group}-{}", property.id).into();
        let row = div()
            .group(hovered.clone())
            .on_children_prepainted(move |cells, _, _| {
                if let Some(value) = cells.get(1) {
                    bounds.borrow_mut().insert(key.clone(), *value);
                }
            })
            .id(ElementId::Name(
                format!("plugin-property-{id}-{}", property.id).into(),
            ))
            .w_full()
            .min_h(px(PROPERTY_ROW_HEIGHT))
            .px(px(CONTENT_INSET - ROW_INSET))
            .py(px(PROPERTY_PADDING_Y))
            .flex()
            .items_start()
            .gap(px(PROPERTY_COLUMN_GAP))
            .rounded(px(RADIUS_SM))
            .line_height(px(PROPERTY_ROW_HEIGHT - 2. * PROPERTY_PADDING_Y))
            .child(
                div()
                    .flex_none()
                    .w(px(label_width))
                    .min_w_0()
                    .text_color(ui.text_muted)
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .child(label),
            )
            // The value takes the rest of the row and wraps there; an editable one's chevron
            // stands at the row's end, as a dropdown field's.
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .items_start()
                    .gap_1()
                    .child(div().flex_1().min_w_0().child(value))
                    .when(property.editable, |value| {
                        value.child(
                            div()
                                .flex_none()
                                .h(px(PROPERTY_ROW_HEIGHT - 2. * PROPERTY_PADDING_Y))
                                .flex()
                                .items_center()
                                .opacity(0.)
                                .group_hover(hovered, |chevron| chevron.opacity(1.))
                                .child(
                                    icon(IconName::ChevronDown, ui.text_muted)
                                        .size(px(CHEVRON_SIZE)),
                                ),
                        )
                    }),
            );
        if !property.editable {
            return row.into_any_element();
        }
        let (list, key) = (id.to_string(), property.id.clone());
        row.cursor_pointer()
            .hover(move |style| style.bg(ui.hover))
            .active(move |style| style.bg(ui.pressed))
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.emit(&list, UiEvent::Activated(key.clone()), cx)
            }))
            .into_any_element()
    }

    /// The width a page's texts have in a window `width` wide; none — the view has no page.
    fn page_room(&self, elements: &[Element], width: f32) -> Option<f32> {
        let page = (0..elements.len()).find(|&index| self.look(index) == Some(Look::Page))?;
        let room = width - 2. * PAGE_SIDE;
        Some(self.style_width(page).map_or(room, |page| page.min(room)))
    }
}
