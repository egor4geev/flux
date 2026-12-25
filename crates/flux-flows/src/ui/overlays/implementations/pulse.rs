use gpui::prelude::*;
use gpui::{AnyElement, Context, Div, FontWeight, Stateful, div, px};

use crate::ui::editor::{FlowsView, PanelLayout, PulseTab};
use crate::ui::overlays::implementations::panels::{bar_divider, list_section};
use crate::view::catalog::installed_plugin_entries;
use flux_base::components as ui;
use flux_base::i18n::tr;
use flux_base::icons::{IconName, icon};
use flux_base::settings::UiStyle;
use flux_base::theme::{self, UiColors};

const HEAD_HEIGHT: f32 = 42.;

impl FlowsView {
    /// The bottom island: the last runs beside the drafts to approve or the queue. A narrow one
    /// shows a list at a time.
    pub(in crate::ui) fn render_pulse(
        &self,
        has_trace: bool,
        layout: PanelLayout,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> Div {
        let style = ui::style(cx);
        let columns = layout.pulse_has_columns();
        let shown = if columns && self.pulse_tab == PulseTab::Runs {
            PulseTab::Approvals
        } else {
            self.pulse_tab
        };
        ui::island(ui, style)
            .when(style == UiStyle::Flat, |island| {
                island.border_t_1().border_color(ui.divider)
            })
            .on_drag_move(cx.listener(
                move |this, event: &gpui::DragMoveEvent<ui::DraggedBottomIslandEdge>, _, cx| {
                    let height = f32::from(event.bounds.bottom() - event.event.position.y)
                        - ui::resize_handle_center(style);
                    this.pulse_height = Some(height);
                    this.pulse_resizing = true;
                    cx.notify();
                },
            ))
            .flex()
            .flex_col()
            .child(self.pulse_head(has_trace, columns, shown, ui, cx))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .when(columns, |body| {
                        body.child(
                            pulse_column("pulse-runs-col")
                                .child(list_section(tr("Recent runs"), ui).pt(px(4.)))
                                .children(self.render_runs(ui, cx)),
                        )
                        .child(div().flex_none().w(px(1.)).h_full().bg(ui.divider))
                    })
                    .child(match shown {
                        PulseTab::Runs => {
                            pulse_column("pulse-narrow-runs").children(self.render_runs(ui, cx))
                        }
                        PulseTab::Approvals => pulse_column("pulse-approvals-col")
                            .children(self.render_approvals(ui, cx)),
                        PulseTab::Queue => {
                            pulse_column("pulse-queue-col").children(self.render_queue(ui, cx))
                        }
                    }),
            )
            .child(ui::bottom_island_resize_handle(
                "pulse-resize",
                self.pulse_resizing,
                ui::resize_handle_center(style),
                ui,
            ))
    }

    fn pulse_head(
        &self,
        has_trace: bool,
        columns: bool,
        shown: PulseTab,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> Div {
        let (approvals, queued, awake) = self.model(cx).map_or((0, 0, false), |model| {
            let state = model.read(cx).snapshot();
            (
                state.pending_approvals.len() + state.private_approvals.len(),
                state.paused_queue.len() + state.digest.len(),
                state.keep_awake_held,
            )
        });
        let mut tabs = vec![PulseTab::Approvals, PulseTab::Queue];
        if !columns {
            tabs.insert(1, PulseTab::Runs);
        }
        let chosen = tabs.iter().position(|tab| *tab == shown).unwrap_or(0);
        let parts: Vec<AnyElement> = tabs
            .iter()
            .map(|tab| match tab {
                PulseTab::Approvals => pulse_tab(tr("Approvals"), approvals, ui.warning),
                PulseTab::Runs => pulse_tab(tr("Runs"), 0, ui.text_muted),
                PulseTab::Queue if columns => pulse_tab(tr("Queue & Digest"), queued, ui.info),
                PulseTab::Queue => pulse_tab(tr("Queue"), queued, ui.info),
            })
            .collect();
        let view = cx.entity().downgrade();
        let segments = self.pulse_segments.control(
            "pulse-tab",
            chosen,
            24.,
            parts,
            move |index, _, cx| {
                let tab = tabs[index];
                let _ = view.update(cx, |this, cx| this.open_pulse(tab, cx));
            },
            ui,
        );
        // The bot shows the same drafts and queue on the phone.
        let remote = columns
            && installed_plugin_entries(cx)
                .iter()
                .any(|plugin| plugin.id() == "flux.remote");
        div()
            .flex_none()
            .h(px(HEAD_HEIGHT))
            .pl(px(14.))
            .pr(px(8.))
            .flex()
            .items_center()
            .gap(px(11.))
            .child(
                div()
                    .text_size(px(theme::TEXT_MD))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(tr("Pulse")),
            )
            .child(segments)
            .child(div().flex_1().min_w_0())
            .when(awake, |head| head.child(awake_mark(columns, ui)))
            .when(remote, |head| {
                head.child(
                    div()
                        .text_size(px(11.5))
                        .text_color(ui.text_muted)
                        .child(tr("Synced with Flux Remote")),
                )
            })
            .when(has_trace, |head| {
                head.child(self.clear_path_button(columns, ui, cx))
                    .child(bar_divider(ui))
            })
            .child(
                ui::icon_button("collapse-pulse", IconName::ChevronDown, ui)
                    .tooltip(ui::tooltip(tr("Collapse Pulse"), None))
                    .on_click(cx.listener(|this, _, _, cx| this.toggle_pulse(cx))),
            )
    }

    fn clear_path_button(&self, wide: bool, ui: UiColors, cx: &mut Context<Self>) -> Stateful<Div> {
        let button = if wide {
            ui::quiet_button("clear-canvas-trace", tr("Clear path"), ui)
        } else {
            ui::icon_button("clear-canvas-trace", IconName::Close, ui)
        };
        button
            .tooltip(ui::tooltip(tr("Hide the run's path on the canvas"), None))
            .on_click(cx.listener(|this, _, _, cx| this.clear_trace(cx)))
    }
}

fn pulse_column(id: &'static str) -> Stateful<Div> {
    div()
        .id(id)
        .flex_1()
        .min_w_0()
        .h_full()
        .overflow_y_scroll()
        .px(px(8.))
        .pt(px(4.))
        .pb(px(10.))
}

fn pulse_tab(label: &'static str, count: usize, color: gpui::Hsla) -> AnyElement {
    div()
        .px(px(9.))
        .flex()
        .items_center()
        .gap(px(6.))
        .text_size(px(theme::TEXT_SM + 0.5))
        .child(label)
        .when(count > 0, |tab| {
            tab.child(ui::badge(count.to_string(), color))
        })
        .into_any_element()
}

/// The Mac is kept awake for a flow.
fn awake_mark(wide: bool, ui: UiColors) -> AnyElement {
    div()
        .id("pulse-awake")
        .flex()
        .items_center()
        .gap(px(4.))
        .text_size(px(11.5))
        .text_color(ui.success)
        .tooltip(ui::tooltip(
            tr("The computer doesn't sleep while a flow works"),
            None,
        ))
        .child(icon(IconName::Bolt, ui.success).size(px(12.)))
        .when(wide, |mark| mark.child(tr("Keep awake")))
        .into_any_element()
}
