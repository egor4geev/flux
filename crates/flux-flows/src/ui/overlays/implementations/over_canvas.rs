use flux_flow::{Flow, NodeId, PauseReason};
use gpui::prelude::*;
use gpui::{AnyElement, Context, Div, FontWeight, MouseButton, Stateful, div, px, relative};

use crate::templates::TemplateKind;
use crate::ui::editor::{FlowsView, LeftTab, PulseTab};
use flux_base::components::{self as ui, NoticeKind};
use flux_base::i18n::tr;
use flux_base::icons::{IconName, icon};
use flux_base::theme::{self, UiColors};

impl FlowsView {
    /// What lies over the canvas, from its top: the bars, the passing notice, the issues, the
    /// empty flow's hint, a draft to approve.
    pub(in crate::ui) fn render_over_canvas(
        &self,
        flow: Option<&Flow>,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let bar = self.state_bar(ui, cx);
        let toast_top = if bar.is_some() { 62. } else { 12. };
        let mut layers: Vec<AnyElement> = Vec::new();
        if flow.is_none_or(|flow| flow.nodes.is_empty()) {
            layers.push(self.render_empty_canvas(flow, ui, cx).into_any_element());
        }
        let notice = self.render_canvas_notice(ui);
        if bar.is_some() || notice.is_some() {
            layers.push(
                div()
                    .absolute()
                    .top(px(10.))
                    .left(px(12.))
                    .right(px(12.))
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(8.))
                    .children(bar)
                    .children(notice)
                    .into_any_element(),
            );
        }
        layers.extend(self.render_approval_toast(toast_top, ui, cx));
        if let Some(flow) = flow
            && self.issues_open
        {
            layers.extend(self.render_issues(flow, ui, cx));
        }
        layers
    }

    /// What holds all the flows: the common stop, or code that waits for the power adapter.
    fn state_bar(&self, ui: UiColors, cx: &mut Context<Self>) -> Option<AnyElement> {
        let model = self.model(cx)?;
        let state = model.read(cx).snapshot();
        let on_battery = state
            .paused_queue
            .iter()
            .any(|item| item.reason == PauseReason::OnBattery);
        if state.kill_switch {
            let button = ui::text_button("bar-resume-all", tr("Resume flows"), false, ui).on_click(
                cx.listener(|this, _, _, cx| {
                    if let Some(model) = this.model(cx) {
                        model.update(cx, |model, cx| model.set_kill_switch(false, cx));
                    }
                }),
            );
            return Some(bar_notice(
                NoticeKind::Error,
                tr("“Stop All” is on: new events are ignored and the queue is on pause."),
                button,
                ui,
            ));
        }
        on_battery.then(|| {
            let button = ui::text_button("bar-open-queue", tr("Queue"), false, ui)
                .on_click(cx.listener(|this, _, _, cx| this.open_pulse(PulseTab::Queue, cx)));
            bar_notice(
                NoticeKind::Info,
                tr("New code tasks wait for the power adapter."),
                button,
                ui,
            )
        })
    }

    pub(in crate::ui) fn open_pulse(&mut self, tab: PulseTab, cx: &mut Context<Self>) {
        self.pulse_open = true;
        self.pulse_tab = tab;
        cx.notify();
    }

    /// The list of what to fix, under the header: a click goes to the block.
    fn render_issues(
        &self,
        flow: &Flow,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let issues = self.flow_issues(flow, cx);
        if issues.is_empty() {
            return None;
        }
        let rows: Vec<AnyElement> = issues
            .into_iter()
            .enumerate()
            .map(|(index, issue)| {
                let title = issue
                    .node
                    .as_ref()
                    .and_then(|id| flow.nodes.iter().find(|node| &node.id == id))
                    .map_or_else(
                        || tr("The whole flow").to_string(),
                        |node| node.title.clone(),
                    );
                self.issue_row(index, title, issue.text(), issue.node, ui, cx)
            })
            .collect();
        Some(
            ui::popover(ui)
                .id("flow-issues")
                .occlude()
                .absolute()
                .top(px(6.))
                .left(px(10.))
                .w(px(310.))
                .max_h(relative(0.8))
                .overflow_y_scroll()
                .p(px(5.))
                .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                    this.issues_open = false;
                    cx.notify();
                }))
                .on_scroll_wheel(|_, _, cx| cx.stop_propagation())
                .child(super::panels::list_section(tr("Issues"), ui).pt(px(6.)))
                .children(rows)
                .into_any_element(),
        )
    }

    fn issue_row(
        &self,
        index: usize,
        title: String,
        text: String,
        node: Option<NodeId>,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        div()
            .id(("flow-issue", index))
            .min_h(px(44.))
            .px(px(9.))
            .py(px(5.))
            .flex()
            .items_center()
            .gap(px(9.))
            .rounded(px(ui::RADIUS_SM))
            .cursor_pointer()
            .hover(move |style| style.bg(ui.hover))
            .child(icon(IconName::Warning, ui.warning).size(px(15.)))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(div().truncate().text_size(px(13.)).child(title))
                    .child(
                        div()
                            .text_size(px(11.5))
                            .text_color(ui.text_muted)
                            .child(text),
                    ),
            )
            .on_click(cx.listener(move |this, _, window, cx| {
                this.issues_open = false;
                window.focus(&this.focus_handle);
                match &node {
                    Some(node) => this.select_node(node.clone(), true, cx),
                    None => this.open_block_picker(None, window, cx),
                }
            }))
            .into_any_element()
    }

    /// The canvas without a block: how to start.
    fn render_empty_canvas(
        &self,
        flow: Option<&Flow>,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        div()
            .id("flows-empty-canvas")
            .absolute()
            .inset_0()
            .overflow_y_scroll()
            .px(px(16.))
            .pt(px(16.))
            .pb(px(62.))
            .flex()
            .flex_col()
            .items_center()
            .child(div().flex_1())
            .child(if flow.is_some() {
                self.empty_flow_hint(ui, cx)
            } else {
                self.first_flow_hint(ui, cx)
            })
            .child(div().flex_1())
    }

    fn empty_flow_hint(&self, ui: UiColors, cx: &mut Context<Self>) -> Div {
        intro(
            IconName::Flows,
            tr("Empty workflow"),
            tr("Drag a block from the list or describe the task to an agent."),
            ui,
        )
        .child(
            div()
                .flex()
                .flex_wrap()
                .justify_center()
                .gap(px(8.))
                .child(
                    ui::text_button("empty-open-blocks", tr("Open “Blocks”"), false, ui)
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.left_menu_open = true;
                            this.left_tab = LeftTab::Blocks;
                            cx.notify();
                        })),
                )
                .child(self.build_button("empty-ai-builder", ui, cx)),
        )
    }

    fn first_flow_hint(&self, ui: UiColors, cx: &mut Context<Self>) -> Div {
        intro(
            IconName::Flows,
            tr("Automate replies and routine checks"),
            tr(
                "Start from a safe template or a blank canvas. Every draft waits for your approval until you turn full autonomy on.",
            ),
            ui,
        )
        .child(
            div()
                .mb(px(14.))
                .flex()
                .flex_wrap()
                .justify_center()
                .gap(px(10.))
                .child(
                    start_card(
                        "empty-template-telegram",
                        IconName::Send,
                        TemplateKind::TelegramResponder.title(),
                        TemplateKind::TelegramResponder.subtitle(),
                        ui,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.create_template(TemplateKind::TelegramResponder, cx)
                    })),
                )
                .child(
                    start_card(
                        "empty-template-tracker",
                        IconName::Board,
                        TemplateKind::TrackerSummon.title(),
                        TemplateKind::TrackerSummon.subtitle(),
                        ui,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.create_template(TemplateKind::TrackerSummon, cx)
                    })),
                )
                .child(
                    start_card(
                        "empty-create-blank",
                        IconName::Plus,
                        tr("Blank canvas"),
                        tr("Put the flow together from blocks yourself"),
                        ui,
                    )
                    .on_click(cx.listener(|this, _, _, cx| this.create_blank(cx))),
                ),
        )
        .child(self.build_button("empty-ai-builder-no-flow", ui, cx))
    }

    fn build_button(&self, id: &'static str, ui: UiColors, cx: &mut Context<Self>) -> AnyElement {
        ui::primary_button(id, self.build_with_label(cx), true, ui)
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(|this, _, window, cx| this.open_ai_builder(window, cx)))
            .into_any_element()
    }
}

/// A line over the canvas with one thing to do about it.
fn bar_notice(
    kind: NoticeKind,
    text: &'static str,
    button: impl IntoElement,
    ui: UiColors,
) -> AnyElement {
    // Opaque under the notice's tint: the canvas goes on below.
    div()
        .occlude()
        .max_w_full()
        .rounded(px(ui::RADIUS_MD))
        .bg(ui.elevated)
        .shadow(ui::island_shadow(ui))
        .child(
            ui::notice_with(
                kind,
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .child(div().min_w_0().child(text))
                    .child(button),
                ui,
            )
            .items_center()
            .min_h(px(40.))
            .py(px(6.))
            .pr(px(7.)),
        )
        .into_any_element()
}

/// The middle of an empty canvas: what it is and a sentence about it.
fn intro(glyph: IconName, title: &'static str, text: &'static str, ui: UiColors) -> Div {
    div()
        .flex_none()
        .w_full()
        .flex()
        .flex_col()
        .items_center()
        .child(icon(glyph, ui.text_muted).size(px(30.)))
        .child(
            div()
                .mt(px(12.))
                .mb(px(4.))
                .text_center()
                .text_size(px(18.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(title),
        )
        .child(
            div()
                .flex()
                .max_w(px(460.))
                .mb(px(18.))
                .text_center()
                .text_size(px(theme::TEXT_MD))
                .line_height(px(20.))
                .text_color(ui.text_muted)
                .child(div().flex_1().min_w_0().child(text)),
        )
}

/// A way to begin the first flow.
fn start_card(
    id: &'static str,
    glyph: IconName,
    title: &'static str,
    text: &'static str,
    ui: UiColors,
) -> Stateful<Div> {
    div()
        .id(id)
        .w(px(186.))
        .p(px(13.))
        .flex()
        .flex_col()
        .gap(px(6.))
        .rounded(px(ui::RADIUS_MD))
        .border_1()
        .border_color(ui.elevated_border)
        .bg(ui.elevated)
        .cursor_pointer()
        .hover(move |style| style.border_color(ui.accent))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(icon(glyph, ui.accent_text).size(px(18.)))
        .child(div().font_weight(FontWeight::MEDIUM).child(title))
        .child(
            div()
                .text_size(px(11.5))
                .line_height(px(16.))
                .text_color(ui.text_muted)
                .child(text),
        )
}
