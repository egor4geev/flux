use flux_flow::{Flow, Node, Zone, ZoneTone};
use gpui::prelude::*;
use gpui::{AnyElement, Context, Div, div, px};

use crate::ui::canvas::{node_kind_line, node_tile, zone_tone_color};
use crate::ui::editor::FlowsView;
use crate::ui::groups::{GroupSelection, Ungroup};
use crate::ui::inspector::{head_text, insp_hint, insp_label, plain_tile};
use crate::ui::overlays::right_head;
use flux_base::components as ui;
use flux_base::i18n::{tr, trn};
use flux_base::icons::IconName;
use flux_base::theme::{self, UiColors};

/// The group's colors with their names.
const TONES: [(ZoneTone, &str); 4] = [
    (ZoneTone::Input, "Cyan"),
    (ZoneTone::Autonomous, "Green"),
    (ZoneTone::Approval, "Yellow"),
    (ZoneTone::Neutral, "Gray"),
];

impl FlowsView {
    pub(in crate::ui) fn multi_head(&self, ui: UiColors, cx: &mut Context<Self>) -> Div {
        let title = trn(
            self.multi_selection.len(),
            "{n} block selected",
            "{n} blocks selected",
        );
        right_head(ui)
            .child(plain_tile(IconName::Flows, ui))
            .child(head_text(title, tr("⇧-click adds and removes blocks"), ui))
            .child(self.close_button(ui, cx))
    }

    /// Several selected blocks: which, and what can be done with all of them.
    pub(in crate::ui) fn render_multi_select_body(
        &self,
        flow: &Flow,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> Div {
        let rows: Vec<AnyElement> = self
            .multi_selection
            .iter()
            .filter_map(|id| flow.node(id))
            .enumerate()
            .map(|(index, node)| self.selected_row(index, node, ui, cx))
            .collect();
        div()
            .child(div().mx(px(-6.)).flex().flex_col().children(rows))
            .child(
                div()
                    .pt(px(14.))
                    .flex()
                    .flex_wrap()
                    .gap(px(7.))
                    .child(
                        ui::text_icon_button(
                            "insp-group-selection",
                            IconName::Board,
                            tr("Group"),
                            ui,
                        )
                        .tooltip(ui::tooltip(
                            tr("Group selected blocks"),
                            ui::shortcut_for(&GroupSelection, cx),
                        ))
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.group_selection(window, cx);
                        })),
                    )
                    .child(
                        ui::text_button("insp-delete-selection", tr("Delete"), true, ui)
                            .on_click(cx.listener(|this, _, _, cx| this.delete_selected_nodes(cx))),
                    ),
            )
    }

    /// One of the selected blocks: a click leaves only it.
    fn selected_row(
        &self,
        index: usize,
        node: &Node,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let id = node.id.clone();
        div()
            .id(("selected-block", index))
            .px(px(6.))
            .py(px(5.))
            .flex()
            .items_center()
            .gap(px(9.))
            .rounded(px(ui::RADIUS_SM))
            .cursor_pointer()
            .hover(move |style| style.bg(ui.hover))
            .child(node_tile(&node.kind, None, (26., 15., 7.), ui, cx))
            .child(head_text(
                node.title.clone(),
                node_kind_line(&node.kind, None, cx),
                ui,
            ))
            .on_click(cx.listener(move |this, _, _, cx| this.select_node(id.clone(), true, cx)))
            .into_any_element()
    }

    pub(in crate::ui) fn zone_head(
        &self,
        zone: &Zone,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> Div {
        right_head(ui)
            .child(plain_tile(IconName::Board, ui))
            .child(head_text(zone.title.clone(), tr("Block group"), ui))
            .child(self.close_button(ui, cx))
    }

    /// A group's name, color and what can be done with it.
    pub(in crate::ui) fn render_zone_body(
        &self,
        zone: &Zone,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> Div {
        let id = zone.id.clone();
        let tones: Vec<AnyElement> = TONES
            .iter()
            .enumerate()
            .map(|(index, &(tone, name))| {
                let chosen = zone.tone == tone;
                div()
                    .id(("zone-tone", index))
                    .h(px(26.))
                    .px(px(9.))
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .rounded(px(7.))
                    .border_1()
                    .border_color(if chosen { ui.accent } else { ui.input_border })
                    .when(chosen, |chip| chip.bg(ui.accent_soft))
                    .when(!chosen, |chip| chip.hover(move |style| style.bg(ui.hover)))
                    .cursor_pointer()
                    .text_size(px(theme::TEXT_SM))
                    .child(
                        div()
                            .size(px(9.))
                            .rounded_full()
                            .bg(zone_tone_color(tone, ui)),
                    )
                    .child(tr(name))
                    .on_click(cx.listener(move |this, _, _, cx| this.set_zone_tone(tone, cx)))
                    .into_any_element()
            })
            .collect();
        div()
            .flex()
            .flex_col()
            .gap(px(14.))
            .child(div().flex().child(
                ui::text_icon_button("zone-rename", IconName::Pencil, tr("Rename"), ui).on_click(
                    cx.listener(move |this, _, window, cx| {
                        this.start_zone_rename(id.clone(), window, cx)
                    }),
                ),
            ))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(5.))
                    .child(insp_label(tr("Color"), ui))
                    .child(div().flex().flex_wrap().gap(px(5.)).children(tones)),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(7.))
                    .child(
                        ui::text_button("zone-select", tr("Select group blocks"), false, ui)
                            .on_click(cx.listener(|this, _, _, cx| this.select_zone_blocks(cx))),
                    )
                    .child(
                        ui::text_button("zone-ungroup", tr("Ungroup"), false, ui)
                            .tooltip(ui::tooltip(
                                tr("The blocks stay"),
                                ui::shortcut_for(&Ungroup, cx),
                            ))
                            .on_click(cx.listener(|this, _, _, cx| this.ungroup(cx))),
                    ),
            )
            .child(insp_hint(
                tr("Dragging the title moves the group with its blocks."),
                ui,
            ))
    }
}
