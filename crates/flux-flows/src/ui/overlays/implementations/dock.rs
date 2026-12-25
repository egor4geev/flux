use gpui::prelude::*;
use gpui::{AnyElement, App, Context, Div, FontWeight, SharedString, div, px};

use crate::ui::editor::{FlowsView, PanelLayout, Redo, Undo};
use crate::ui::groups;
use crate::ui::overlays::floating_bar;
use crate::ui::overlays::implementations::panels::{bar_button, bar_divider};
use crate::view::ai_builder::builder_agent_short_name;
use flux_base::components as ui;
use flux_base::i18n::{tr, trf};
use flux_base::icons::{IconName, icon};
use flux_base::theme::UiColors;

/// Under this width of the middle island only the main labels stay.
const COMPACT_WIDTH: f32 = 820.;
/// Under this width the dock has no «−», «+» and no lines.
const NARROW_WIDTH: f32 = 540.;

impl FlowsView {
    /// «Build with Claude»: the agent of the open chat, else of the next one.
    pub(in crate::ui) fn build_with_label(&self, cx: &App) -> String {
        trf("Build with {0}", &[&self.builder_agent_name(cx)])
    }

    pub(in crate::ui) fn builder_agent_name(&self, cx: &App) -> String {
        self.builder_factory_shown(cx).map_or_else(
            || builder_agent_short_name(cx),
            |factory| factory.descriptor().name.clone(),
        )
    }

    /// The bar over the canvas' lower edge: blocks, the builder, the edits, the zoom, the Pulse.
    pub(in crate::ui) fn render_dock(
        &self,
        has_flow: bool,
        layout: PanelLayout,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> Div {
        let compact = layout.center_width < COMPACT_WIDTH;
        let narrow = layout.center_width < NARROW_WIDTH;
        div()
            .absolute()
            .bottom(px(12.))
            .left(px(10.))
            .right(px(10.))
            .flex()
            .justify_center()
            .child(
                floating_bar(ui::style(cx), ui)
                    .h(px(42.))
                    .px(px(6.))
                    .flex()
                    .items_center()
                    .gap(px(3.))
                    .when(has_flow, |bar| {
                        bar.children(self.dock_building(compact, ui, cx))
                            .when(!narrow, |bar| bar.child(bar_divider(ui).mx(px(3.))))
                            .children(self.dock_history(ui, cx))
                            .when(!narrow, |bar| bar.child(bar_divider(ui).mx(px(3.))))
                            .children(self.dock_zoom(compact, narrow, ui, cx))
                            .children(self.dock_arranging(compact, ui, cx))
                            .when(!narrow, |bar| bar.child(bar_divider(ui).mx(px(3.))))
                    })
                    .child(self.dock_pulse(ui, cx)),
            )
    }

    fn dock_building(
        &self,
        compact: bool,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> [AnyElement; 2] {
        let label = self.build_with_label(cx);
        let busy = self
            .visible_builder()
            .is_some_and(|b| b.session.read(cx).model().is_working());
        let shown = self.builder_visible() && self.step_chat.is_none();
        let add = bar_button("dock-add-block", None, None, self.picker_open, ui)
            .text_color(ui.foreground)
            .font_weight(FontWeight::MEDIUM)
            .child(icon(IconName::Plus, ui.accent_text).size(px(15.)))
            .child(tr("Block"))
            .tooltip(ui::tooltip(tr("Add block"), None))
            .on_click(cx.listener(|this, _, window, cx| {
                if this.picker_open {
                    this.close_block_picker(window, cx);
                } else {
                    this.open_block_picker(None, window, cx);
                }
            }));
        let build = bar_button("dock-ai-builder", None, None, shown, ui)
            .child(self.builder_icon(15., ui, cx))
            .when(!compact, |button| {
                button.child(if busy {
                    tr("Building…").to_string()
                } else {
                    label.clone()
                })
            })
            .tooltip(ui::tooltip(label, None))
            .on_click(cx.listener(|this, _, window, cx| {
                if this.step_chat.take().is_none() && this.builder_visible() {
                    this.close_ai_builder(window, cx);
                } else {
                    this.open_ai_builder(window, cx);
                }
            }));
        [add.into_any_element(), build.into_any_element()]
    }

    fn dock_history(&self, ui: UiColors, cx: &mut Context<Self>) -> [AnyElement; 2] {
        let (can_undo, can_redo) = (self.can_undo(), self.can_redo());
        [
            ui::available(
                bar_button("dock-undo", Some(IconName::Rollback), None, false, ui)
                    .tooltip(ui::tooltip(tr("Undo"), ui::shortcut_for(&Undo, cx))),
                can_undo,
            )
            .when(can_undo, |button| {
                button.on_click(cx.listener(|this, _, _, cx| this.undo(cx)))
            })
            .into_any_element(),
            ui::available(
                bar_button("dock-redo", Some(IconName::Forward), None, false, ui)
                    .tooltip(ui::tooltip(tr("Redo"), ui::shortcut_for(&Redo, cx))),
                can_redo,
            )
            .when(can_redo, |button| {
                button.on_click(cx.listener(|this, _, _, cx| this.redo(cx)))
            })
            .into_any_element(),
        ]
    }

    fn dock_zoom(
        &self,
        compact: bool,
        narrow: bool,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let percent = format!("{} %", (self.camera.zoom * 100.0).round() as i32);
        let mut parts = Vec::with_capacity(4);
        if !narrow {
            parts.push(
                bar_button("dock-zoom-out", Some(IconName::Minus), None, false, ui)
                    .tooltip(ui::tooltip(tr("Zoom out"), None))
                    .on_click(cx.listener(|this, _, _, cx| this.zoom_step(false, cx)))
                    .into_any_element(),
            );
        }
        parts.push(
            bar_button("dock-zoom-reset", None, Some(percent.into()), false, ui)
                .min_w(px(50.))
                .px(px(4.))
                .tooltip(ui::tooltip(tr("Reset zoom to 100%"), None))
                .on_click(cx.listener(|this, _, _, cx| this.reset_zoom_100(cx)))
                .into_any_element(),
        );
        if !narrow {
            parts.push(
                bar_button("dock-zoom-in", Some(IconName::Plus), None, false, ui)
                    .tooltip(ui::tooltip(tr("Zoom in"), None))
                    .on_click(cx.listener(|this, _, _, cx| this.zoom_step(true, cx)))
                    .into_any_element(),
            );
        }
        parts.push(
            bar_button(
                "dock-fit-view",
                Some(IconName::Fit),
                wide(compact, tr("Fit")),
                false,
                ui,
            )
            .tooltip(ui::tooltip(tr("Show the whole flow"), None))
            .on_click(cx.listener(|this, _, _, cx| this.fit_view(cx)))
            .into_any_element(),
        );
        parts
    }

    fn dock_arranging(
        &self,
        compact: bool,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let has_nodes = self
            .current_flow(cx)
            .is_some_and(|flow| !flow.nodes.is_empty());
        let mut parts = vec![
            ui::available(
                bar_button(
                    "dock-auto-layout",
                    Some(IconName::Flows),
                    wide(compact, tr("Align")),
                    false,
                    ui,
                )
                .tooltip(ui::tooltip(tr("Auto-layout blocks"), None)),
                has_nodes,
            )
            .when(has_nodes, |button| {
                button.on_click(cx.listener(|this, _, _, cx| this.auto_layout_current(cx)))
            })
            .into_any_element(),
        ];
        if self.multi_selection.len() > 1 {
            parts.push(
                bar_button(
                    "dock-group",
                    Some(IconName::Board),
                    wide(compact, tr("Group")),
                    false,
                    ui,
                )
                .tooltip(ui::tooltip(
                    tr("Group selected blocks"),
                    ui::shortcut_for(&groups::GroupSelection, cx),
                ))
                .on_click(cx.listener(|this, _, window, cx| this.group_selection(window, cx)))
                .into_any_element(),
            );
        }
        parts
    }

    fn dock_pulse(&self, ui: UiColors, cx: &mut Context<Self>) -> AnyElement {
        let waiting = self.model(cx).map_or(0, |model| {
            let state = model.read(cx).snapshot();
            state.pending_approvals.len() + state.private_approvals.len()
        });
        let glyph = if self.pulse_open {
            IconName::ChevronDown
        } else {
            IconName::ChevronUp
        };
        bar_button(
            "dock-toggle-pulse",
            None,
            Some(tr("Pulse").into()),
            self.pulse_open,
            ui,
        )
        .when(waiting > 0, |button| {
            button.child(ui::badge(waiting.to_string(), ui.warning))
        })
        .child(icon(glyph, ui.text_muted).size(px(12.)))
        .tooltip(ui::tooltip(tr("Runs, approvals and the queue"), None))
        .on_click(cx.listener(|this, _, _, cx| this.toggle_pulse(cx)))
        .into_any_element()
    }
}

/// A label that only a wide dock has room for.
fn wide(compact: bool, label: &'static str) -> Option<SharedString> {
    (!compact).then(|| label.into())
}
