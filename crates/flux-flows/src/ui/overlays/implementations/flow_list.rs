use flux_flow::{Flow, FlowScope, RunLogEntry};
use gpui::prelude::*;
use gpui::{
    AnyElement, Context, Div, FontWeight, MouseButton, MouseDownEvent, SharedString, Stateful, div,
    px,
};

use crate::model::flow_list::{flow_start_label, flow_status};
use crate::model::summary::now_unix;
use crate::templates::TemplateKind;
use crate::ui::editor::{FlowsView, trigger_label};
use crate::ui::overlays::flow_source_tags;
use crate::ui::overlays::implementations::panels::{list_note, list_section, tone_color};
use flux_base::components as ui;
use flux_base::i18n::{tr, trf, trn};
use flux_base::icons::{IconName, icon};
use flux_base::theme::{self, UiColors};

/// What a flow works on, in the tooltip of its row.
fn scope_label(scope: &FlowScope) -> String {
    match scope {
        FlowScope::Global => tr("Global").to_string(),
        FlowScope::Project { project_id, .. } => project_id.clone(),
        FlowScope::ProjectGroup { group_id } => group_id.clone(),
    }
}

impl FlowsView {
    /// The «Automations» tab: the flows, and what a new one can start from.
    pub(super) fn render_flows_list(&self, ui: UiColors, cx: &mut Context<Self>) -> Stateful<Div> {
        let (flows, runs) = self
            .model(cx)
            .map(|model| {
                let model = model.read(cx);
                (model.snapshot().flows.clone(), model.recent_runs().to_vec())
            })
            .unwrap_or_default();
        let on = flows.iter().filter(|flow| flow.enabled).count();
        let rows: Vec<AnyElement> = flows
            .iter()
            .map(|flow| {
                let last = runs.iter().rev().find(|run| run.flow_id == flow.id);
                self.render_flow_row(flow, last, ui, cx)
            })
            .collect();
        div()
            .id("flows-sidebar-list")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .px(px(8.))
            .pb(px(10.))
            .child(list_section(tr("My automations"), ui).when(on > 0, |row| {
                row.child(
                    div()
                        .font_weight(FontWeight::NORMAL)
                        .child(trf("{0} on", &[&on.to_string()])),
                )
            }))
            .when(flows.is_empty(), |list| {
                list.child(list_note(
                    tr("No flows yet. Pick a template below to get started."),
                    ui,
                ))
            })
            .children(rows)
            .child(list_section(tr("New flow"), ui))
            .child(
                self.new_flow_row("new-blank-flow", tr("Blank canvas"), ui)
                    .child(icon(IconName::Plus, ui.text_muted).size(px(15.)))
                    .child(tr("Blank canvas"))
                    .on_click(cx.listener(|this, _, _, cx| this.create_blank(cx))),
            )
            .child(self.template_row(
                "new-template-telegram",
                TemplateKind::TelegramResponder,
                IconName::Send,
                ui,
                cx,
            ))
            .child(self.template_row(
                "new-template-tracker",
                TemplateKind::TrackerSummon,
                IconName::Board,
                ui,
                cx,
            ))
            .child({
                let label = self.build_with_label(cx);
                self.new_flow_row(
                    "new-with-builder",
                    tr("Describe the automation in words"),
                    ui,
                )
                .child(self.builder_icon(15., ui, cx))
                .child(div().min_w_0().truncate().child(label))
                .on_click(cx.listener(|this, _, window, cx| {
                    this.open_ai_builder(window, cx);
                    this.ai_builder_mode = crate::view::ai_builder::AiBuilderMode::CreateNew;
                }))
            })
    }

    fn render_flow_row(
        &self,
        flow: &Flow,
        last_run: Option<&RunLogEntry>,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let id = flow.id.clone();
        let selected = self.selected_flow.as_ref() == Some(&id);
        let (stopped, running, approvals) = self.model(cx).map_or((false, false, 0), |model| {
            let state = model.read(cx).snapshot();
            (
                state.kill_switch,
                state.active_flow_ids.contains(&id),
                state
                    .pending_approvals
                    .iter()
                    .filter(|a| a.flow_id == id)
                    .count(),
            )
        });
        let status = if running {
            (tr("Running…").to_string(), ui.accent_text)
        } else {
            let issues = self.flow_issues(flow, cx).len();
            let status = flow_status(flow, stopped, issues, approvals, last_run, now_unix());
            (status.text, tone_color(status.tone, ui))
        };
        let start = flow_start_label(flow, |cfg| trigger_label(&cfg.trigger_id).to_string());
        let about = format!(
            "{start} · {}",
            trn(flow.nodes.len(), "{n} block", "{n} blocks")
        );
        let mut sources = vec![scope_label(&flow.scope)];
        sources.extend(flow_source_tags(flow, cx));
        let (select_id, menu_id) = (id.clone(), id.clone());
        div()
            .id(SharedString::from(format!("flow-row-{}", id.0)))
            .group("flow-row")
            .relative()
            .mb(px(2.))
            .pl(px(9.))
            .pr(px(46.))
            .py(px(7.))
            .rounded(px(ui::RADIUS_SM))
            .cursor_pointer()
            .when(selected, |row| row.bg(ui.list_selected))
            .when(!selected, |row| row.hover(move |style| style.bg(ui.hover)))
            .tooltip(ui::tooltip(sources.join(" · "), None))
            .on_click(cx.listener(move |this, _, _, cx| this.select_flow(select_id.clone(), cx)))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    this.open_list_menu(menu_id.clone(), event.position, window, cx);
                }),
            )
            .child(
                div()
                    .truncate()
                    .text_size(px(theme::TEXT_MD))
                    .line_height(px(18.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(if flow.enabled {
                        ui.foreground
                    } else {
                        ui.text_soft
                    })
                    .child(flow.name.clone()),
            )
            .child(
                div()
                    .truncate()
                    .text_size(px(11.5))
                    .line_height(px(15.))
                    .text_color(ui.text_muted)
                    .child(about),
            )
            .child(
                div()
                    .truncate()
                    .text_size(px(11.5))
                    .line_height(px(15.))
                    .text_color(status.1)
                    .child(status.0),
            )
            .child(self.flow_row_controls(flow, selected, ui, cx))
            .into_any_element()
    }

    /// The switch of a row and, under it, its menu's button: on the row under the mouse and on
    /// the selected one.
    fn flow_row_controls(
        &self,
        flow: &Flow,
        selected: bool,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> Div {
        let id = flow.id.clone();
        let enabled = flow.enabled;
        let (toggle_id, menu_id) = (id.clone(), id.clone());
        div()
            .absolute()
            .top(px(8.))
            .right(px(6.))
            .flex()
            .flex_col()
            .items_end()
            .gap(px(4.))
            .child(
                ui::switch(
                    SharedString::from(format!("flow-enable-{}", id.0)),
                    enabled,
                    ui,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    cx.stop_propagation();
                    this.set_flow_on(&toggle_id, !enabled, cx);
                })),
            )
            .child(
                ui::icon_button(
                    SharedString::from(format!("flow-menu-{}", id.0)),
                    IconName::More,
                    ui,
                )
                .h(px(24.))
                .tooltip(ui::tooltip(tr("More actions"), None))
                .when(!selected, |button| {
                    button
                        .opacity(0.)
                        .group_hover("flow-row", |style| style.opacity(1.))
                })
                .on_click(cx.listener(
                    move |this, event: &gpui::ClickEvent, window, cx| {
                        cx.stop_propagation();
                        this.open_list_menu(menu_id.clone(), event.position(), window, cx);
                    },
                )),
            )
    }

    /// A row of «New flow»; its icon and label are the caller's.
    fn new_flow_row(&self, id: &'static str, hint: &'static str, ui: UiColors) -> Stateful<Div> {
        div()
            .id(id)
            // Rows that touch would both take a click on the line between them.
            .mt(px(1.))
            .h(px(31.))
            .px(px(9.))
            .flex()
            .items_center()
            .gap(px(9.))
            .rounded(px(ui::RADIUS_SM))
            .text_size(px(theme::TEXT_MD))
            .text_color(ui.text_soft)
            .cursor_pointer()
            .hover(move |style| style.bg(ui.hover).text_color(ui.foreground))
            .tooltip(ui::tooltip(hint, None))
    }

    fn template_row(
        &self,
        id: &'static str,
        kind: TemplateKind,
        glyph: IconName,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        self.new_flow_row(id, kind.subtitle(), ui)
            .child(icon(glyph, ui.text_muted).size(px(15.)))
            .child(div().min_w_0().truncate().child(kind.title()))
            .on_click(cx.listener(move |this, _, _, cx| this.create_template(kind, cx)))
    }
}
