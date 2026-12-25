use flux_flow::{Flow, FlowScope, FluxOpConfig};
use gpui::prelude::*;
use gpui::{Context, Div, div};

use crate::ui::editor::FlowsView;
use crate::ui::inspector::{
    append_text, flow_template_vars, insp_field, insp_hint, insp_section, insp_toggle, insp_vars,
};
use flux_base::components as ui;
use flux_base::i18n::{tr, trf};
use flux_base::theme::UiColors;

impl FlowsView {
    pub(super) fn render_flux_op_inspector(
        &self,
        flow: &Flow,
        op: &FluxOpConfig,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> Div {
        match op {
            FluxOpConfig::Notify { .. } => self.notify_section(flow, ui, cx),
            FluxOpConfig::ProjectCheck { .. } => insp_section(tr("Command"), ui)
                .child(insp_field(tr("Command"), self.fluxop_primary_input.clone(), ui))
                .child(insp_field(tr("Timeout (sec)"), self.fluxop_secondary_input.clone(), ui))
                .child(insp_hint(
                    tr(
                        "Runs in the resolved project or isolated worktree with a shared build cache. Non-zero exit routes to the “failed” port.",
                    ),
                    ui,
                )),
            FluxOpConfig::GitWorktree { .. } => insp_section(tr("Git worktree"), ui)
                .child(insp_field(tr("Branch template"), self.fluxop_primary_input.clone(), ui))
                .child(insp_toggle(
                    "insp-wt-cleanup",
                    tr("Remove worktree after run"),
                    None,
                    self.fluxop_bool_flag,
                    ui,
                    cx,
                    |this, on| this.fluxop_bool_flag = on,
                ))
                .child(insp_hint(
                    tr(
                        "Creates an isolated git worktree under Flux storage so downstream agents and checks never touch your active branch.",
                    ),
                    ui,
                )),
            FluxOpConfig::RouteProjectGroup => self.project_route_section(flow, ui, cx),
        }
    }

    fn notify_section(&self, flow: &Flow, ui: UiColors, cx: &mut Context<Self>) -> Div {
        insp_section(tr("Message"), ui)
            .child(insp_field(
                tr("Title"),
                self.fluxop_primary_input.clone(),
                ui,
            ))
            .child(insp_field(
                tr("Message"),
                self.fluxop_secondary_input.clone(),
                ui,
            ))
            .child(insp_vars(
                "notify-var-chip",
                flow_template_vars(flow).iter().map(|var| var.to_string()),
                tr("Insert into message"),
                ui,
                cx,
                |this, var, cx| append_text(&this.fluxop_secondary_input.clone(), var, true, cx),
            ))
            .child(insp_toggle(
                "insp-notify-remote",
                tr("Also send to Flux Remote"),
                Some(tr(
                    "Forwards this report to your Telegram bot in addition to Flux notifications",
                )),
                self.fluxop_bool_flag,
                ui,
                cx,
                |this, on| this.fluxop_bool_flag = on,
            ))
    }

    fn project_route_section(&self, flow: &Flow, ui: UiColors, cx: &mut Context<Self>) -> Div {
        let group = match &flow.scope {
            FlowScope::ProjectGroup { group_id } => self
                .project_groups(cx)
                .into_iter()
                .find(|group| &group.id == group_id),
            _ => None,
        };
        let about = match &group {
            Some(group) => trf(
                "Group “{0}”: {1} projects, {2} routing rules.",
                &[
                    &group.name,
                    &group.projects.len().to_string(),
                    &group.rules.len().to_string(),
                ],
            ),
            None => tr(
                "Select a project group in Flow settings so this block can route incoming events to the matching repository.",
            )
            .to_string(),
        };
        insp_section(tr("Project group"), ui)
            .child(insp_hint(about, ui))
            .child(
                div().flex().child(
                    ui::text_button(
                        "insp-route-open-flow-settings",
                        tr("Configure project groups"),
                        false,
                        ui,
                    )
                    .on_click(cx.listener(|this, _, _, cx| this.open_flow_settings(cx))),
                ),
            )
    }
}
