use flux_flow::Flow;
use gpui::prelude::*;
use gpui::{AnyElement, Context, Div, FontWeight, Hsla, div, px};

use crate::ui::editor::{FlowsView, PanelLayout};
use crate::ui::overlays::implementations::panels::{bar_button, bar_divider};
use flux_base::components as ui;
use flux_base::i18n::{tr, trn};
use flux_base::icons::{IconName, icon};
use flux_base::theme::{self, UiColors};

/// Under this width of the middle island its buttons are icons alone.
const COMPACT_WIDTH: f32 = 660.;
/// Under this width the state is a dot without words.
const NARROW_WIDTH: f32 = 540.;

impl FlowsView {
    /// The middle island's header: the open flow, its state and what can be done with it.
    pub(in crate::ui) fn render_header(
        &self,
        flow: Option<&Flow>,
        layout: PanelLayout,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> Div {
        let compact = layout.center_width < COMPACT_WIDTH;
        let narrow = layout.center_width < NARROW_WIDTH;
        let stopped = self.is_stopped(cx);
        div()
            .flex_none()
            .h(px(ui::metrics(cx).tab_strip))
            .pl(px(10.))
            .pr(px(8.))
            .flex()
            .items_center()
            .gap(px(7.))
            .border_b_1()
            .border_color(ui.divider)
            .when(!layout.left, |header| {
                header.child(
                    ui::icon_button("expand-left-menu", IconName::Sidebar, ui)
                        .tooltip(ui::tooltip(tr("Show the list of automations"), None))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.left_menu_open = true;
                            cx.notify();
                        })),
                )
            })
            .map(|header| match flow {
                Some(flow) => header
                    .child(self.header_name(flow, ui, cx))
                    .child(self.header_state(flow, stopped, narrow, ui, cx))
                    .children(self.header_issues(flow, narrow, ui, cx))
                    .child(div().flex_1().min_w_0())
                    .child(self.header_switch(flow, ui, cx))
                    .child(self.test_button(flow, compact, ui, cx))
                    .child(self.settings_button(ui, cx))
                    .child(bar_divider(ui)),
                None => header.child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .pl(px(4.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(tr("Automations")),
                ),
            })
            .child(self.stop_all_button(stopped, compact, ui, cx))
    }

    pub(in crate::ui) fn is_stopped(&self, cx: &gpui::App) -> bool {
        self.model(cx)
            .is_some_and(|model| model.read(cx).snapshot().kill_switch)
    }

    /// The settings of the open flow are what the right island shows.
    fn settings_shown(&self) -> bool {
        self.inspector_open
            && self.selected_node.is_none()
            && self.selected_zone.is_none()
            && self.multi_selection.is_empty()
    }

    fn toggle_flow_settings(&mut self, cx: &mut Context<Self>) {
        if self.settings_shown() {
            self.close_inspector_commit(cx);
        } else {
            self.reset_canvas_selection();
            self.open_flow_settings(cx);
        }
    }

    fn header_name(&self, flow: &Flow, ui: UiColors, cx: &mut Context<Self>) -> AnyElement {
        div()
            .id("flow-header-name")
            .min_w(px(56.))
            .h(px(28.))
            .px(px(7.))
            .flex()
            .items_center()
            .rounded(px(ui::RADIUS_SM))
            .cursor_pointer()
            .hover(move |style| style.bg(ui.hover))
            .tooltip(ui::tooltip(tr("Flow settings"), None))
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .text_size(px(theme::TEXT_MD))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(flow.name.clone()),
            )
            .on_click(cx.listener(|this, _, _, cx| this.toggle_flow_settings(cx)))
            .into_any_element()
    }

    /// «Active», «2 running», «All stopped»: a dot and the words.
    fn header_state(
        &self,
        flow: &Flow,
        stopped: bool,
        narrow: bool,
        ui: UiColors,
        cx: &gpui::App,
    ) -> AnyElement {
        let (running, paused) = self.model(cx).map_or((0, 0), |model| {
            let state = model.read(cx).snapshot();
            // Of this flow alone: the words stand right after its name.
            let running = state.active_flow_ids.iter().filter(|id| **id == flow.id);
            let paused = state
                .paused_queue
                .iter()
                .filter(|run| run.flow_id == flow.id);
            (running.count(), paused.count())
        });
        let (text, color): (String, Hsla) = if stopped {
            (tr("All stopped").to_string(), ui.error)
        } else if running > 0 {
            (trn(running, "{n} running", "{n} running"), ui.accent_text)
        } else if paused > 0 {
            (trn(paused, "{n} paused", "{n} paused"), ui.warning)
        } else if flow.enabled {
            (tr("Active").to_string(), ui.success)
        } else {
            (tr("Off").to_string(), ui.text_muted)
        };
        div()
            .id("flow-header-state")
            .flex_none()
            .flex()
            .items_center()
            .gap(px(6.))
            .text_size(px(theme::TEXT_SM))
            .text_color(color)
            .child(if running > 0 && !stopped {
                ui::pulse_dot("flow-header-running", 7., color)
            } else {
                div()
                    .flex_none()
                    .size(px(7.))
                    .rounded_full()
                    .bg(color)
                    .into_any_element()
            })
            .map(|state| {
                if narrow {
                    state.tooltip(ui::tooltip(text, None))
                } else {
                    state.child(text)
                }
            })
            .into_any_element()
    }

    /// «3 issues»: opens the list of them; nothing when all is well.
    fn header_issues(
        &self,
        flow: &Flow,
        narrow: bool,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        // An empty flow says what to do on the canvas.
        let count = if flow.nodes.is_empty() {
            0
        } else {
            self.flow_issues(flow, cx).len()
        };
        if count == 0 {
            return None;
        }
        let words = trn(count, "{n} issue", "{n} issues");
        let button = div()
            .id("flow-header-issues")
            .flex_none()
            .h(px(28.))
            .px(px(6.))
            .flex()
            .items_center()
            .gap(px(5.))
            .rounded(px(ui::RADIUS_SM))
            .text_size(px(theme::TEXT_SM))
            .text_color(ui.warning)
            .cursor_pointer()
            .when(self.issues_open, |button| {
                button.bg(UiColors::tint(ui.warning, 0.12))
            })
            .when(!self.issues_open, |button| {
                button.hover(move |style| style.bg(ui.hover))
            })
            .tooltip(ui::tooltip(tr("What to fix in this flow"), None))
            .child(icon(IconName::Warning, ui.warning).size(px(14.)))
            .child(if narrow { count.to_string() } else { words })
            .on_click(cx.listener(|this, _, _, cx| {
                this.issues_open = !this.issues_open;
                cx.notify();
            }));
        Some(button.into_any_element())
    }

    fn header_switch(&self, flow: &Flow, ui: UiColors, cx: &mut Context<Self>) -> AnyElement {
        let (id, enabled) = (flow.id.clone(), flow.enabled);
        ui::switch("flow-header-enabled", enabled, ui)
            .flex_none()
            .tooltip(ui::tooltip(
                if enabled {
                    tr("Turn off")
                } else {
                    tr("Turn on")
                },
                None,
            ))
            .on_click(cx.listener(move |this, _, _, cx| this.set_flow_on(&id, !enabled, cx)))
            .into_any_element()
    }

    /// «Test run», and «Interrupt» while it goes.
    fn test_button(
        &self,
        flow: &Flow,
        compact: bool,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let busy = self
            .model(cx)
            .is_some_and(|model| model.read(cx).is_dry_run_busy(&flow.id));
        let enabled = busy || !flow.nodes.is_empty();
        let (glyph, label, hint) = if busy {
            (IconName::Stop, tr("Interrupt"), tr("Stop the test run"))
        } else {
            (
                IconName::Play,
                tr("Test run"),
                tr("Checks the flow without sending anything outside"),
            )
        };
        let button = if compact {
            ui::text_icon_button("flow-header-test", glyph, "", ui)
        } else {
            ui::text_icon_button("flow-header-test", glyph, label, ui)
        };
        ui::available(button.flex_none().tooltip(ui::tooltip(hint, None)), enabled)
            .when(enabled, |button| {
                button.on_click(cx.listener(move |this, _, _, cx| {
                    if busy {
                        this.stop_dry_run(cx);
                    } else {
                        this.trigger_dry_run(cx);
                    }
                }))
            })
            .into_any_element()
    }

    fn settings_button(&self, ui: UiColors, cx: &mut Context<Self>) -> AnyElement {
        bar_button(
            "flow-header-settings",
            Some(IconName::Settings),
            None,
            self.settings_shown(),
            ui,
        )
        .h(px(28.))
        .tooltip(ui::tooltip(tr("Flow settings"), None))
        .on_click(cx.listener(|this, _, _, cx| this.toggle_flow_settings(cx)))
        .into_any_element()
    }

    /// Stops every flow at once, and lets them go on.
    fn stop_all_button(
        &self,
        stopped: bool,
        compact: bool,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (id, glyph, label) = if stopped {
            ("resume-all-flows", IconName::Play, tr("Resume All"))
        } else {
            ("stop-all-flows", IconName::Stop, tr("Stop All"))
        };
        let color = if stopped { ui.error } else { ui.text_soft };
        div()
            .id(id)
            .flex_none()
            .h(px(28.))
            .px(px(if compact { 8. } else { 10. }))
            .flex()
            .items_center()
            .gap(px(6.))
            .rounded(px(ui::RADIUS_SM))
            .border_1()
            .border_color(if stopped {
                UiColors::tint(ui.error, 0.4)
            } else {
                gpui::transparent_black()
            })
            .text_size(px(theme::TEXT_SM + 0.5))
            .text_color(color)
            .whitespace_nowrap()
            .cursor_pointer()
            .hover(move |style| style.bg(ui.hover).text_color(ui.error))
            .tooltip(ui::tooltip(
                if stopped {
                    tr("Let all the automations go on")
                } else {
                    tr("Stop all the automations")
                },
                None,
            ))
            .child(icon(glyph, color).size(px(14.)))
            .when(!compact, |button| button.child(label))
            .on_click(cx.listener(move |this, _, _, cx| {
                if let Some(model) = this.model(cx) {
                    model.update(cx, |model, cx| model.set_kill_switch(!stopped, cx));
                }
            }))
            .into_any_element()
    }
}
