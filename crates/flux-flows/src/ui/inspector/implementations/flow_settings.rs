use flux_flow::{DryRunReport, Flow, FlowScope, NodeKind, RunStatus};
use gpui::prelude::*;
use gpui::{Context, Div, div, px};

use crate::errors::localized_error;
use crate::service::pause_reason_label;
use crate::summary::localized_run_summary;
use crate::ui::editor::{FlowsView, run_status_label};
use crate::ui::inspector::{
    insp_field, insp_group, insp_hint, insp_options, insp_section, readonly_kv,
};
use flux_base::components::{self as ui, NoticeKind};
use flux_base::i18n::{tr, trf};
use flux_base::icons::IconName;
use flux_base::theme::{self, UiColors};

impl FlowsView {
    /// The settings of the whole flow: its name, where it works, who sends, a test of it.
    pub(super) fn render_flow_settings(
        &self,
        flow: &Flow,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> Div {
        let (busy, report, error) = self.model(cx).map_or((false, None, None), |model| {
            let model = model.read(cx);
            (
                model.is_dry_run_busy(&flow.id),
                model.last_dry_run(&flow.id).cloned(),
                model.last_error().map(localized_error),
            )
        });
        let sends = flow.nodes.iter().any(|node| match &node.kind {
            NodeKind::Approval(_) => true,
            NodeKind::PluginAction(cfg) => cfg.write,
            _ => false,
        });
        let autonomy = flow.is_full_autonomy_valid();
        div()
            .children(error.map(|error| self.flow_error(error, ui, cx)))
            .child(div().pt(px(4.)).flex().child(insp_field(
                tr("Flow name"),
                self.name_input.clone(),
                ui,
            )))
            .child(self.scope_section(ui, cx))
            .when(
                matches!(self.form_scope, FlowScope::ProjectGroup { .. }),
                |body| body.child(self.render_project_groups_section(ui, cx)),
            )
            .when(sends, |body| {
                body.child(self.render_approval_trust_section(flow.private, autonomy, ui, cx))
            })
            .child(self.dry_run_section(busy, report.as_ref(), ui, cx))
            .child(
                insp_group(ui).child(
                    div().flex().child(
                        ui::text_icon_button(
                            "insp-delete-flow",
                            IconName::Trash,
                            tr("Delete flow"),
                            ui,
                        )
                        .text_color(ui.error)
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.request_delete_selected(window, cx)
                        })),
                    ),
                ),
            )
    }

    /// What went wrong with the flows' own files, until the user closes it.
    fn flow_error(&self, error: String, ui: UiColors, cx: &mut Context<Self>) -> Div {
        ui::notice_with(
            NoticeKind::Error,
            div()
                .flex()
                .items_start()
                .gap(px(8.))
                .child(div().flex_1().min_w_0().child(error))
                .child(
                    ui::icon_button("dismiss-flow-error", IconName::Close, ui)
                        .size(px(22.))
                        .tooltip(ui::tooltip(tr("Hide"), None))
                        .on_click(cx.listener(|this, _, _, cx| {
                            if let Some(model) = this.model(cx) {
                                model.update(cx, |model, cx| model.clear_error(cx));
                            }
                        })),
                ),
            ui,
        )
        .mb(px(10.))
    }

    fn scope_section(&self, ui: UiColors, cx: &mut Context<Self>) -> Div {
        let scope = &self.form_scope;
        // A click on «Current project» can only be refused where there is no project: it isn't an
        // edit, so the row handles its clicks itself.
        let kinds = [
            (
                0,
                tr("Global").to_string(),
                matches!(scope, FlowScope::Global),
            ),
            (
                1,
                tr("Current project").to_string(),
                matches!(scope, FlowScope::Project { .. }),
            ),
            (
                2,
                tr("Project group").to_string(),
                matches!(scope, FlowScope::ProjectGroup { .. }),
            ),
        ];
        let folder = match scope {
            FlowScope::Project { path, .. } => Some(path.display().to_string()),
            _ => None,
        };
        insp_section(tr("Scope"), ui)
            .child(insp_options(
                "flow-scope",
                None,
                kinds,
                ui,
                cx,
                |this, kind, cx| {
                    let scope = match kind {
                        0 => Some(FlowScope::Global),
                        1 => this.current_project_scope(),
                        _ => Some(FlowScope::ProjectGroup {
                            group_id: this
                                .project_groups(cx)
                                .first()
                                .map(|group| group.id.clone())
                                .unwrap_or_default(),
                        }),
                    };
                    match scope {
                        Some(scope) => this.form_scope = scope,
                        None => this.show_notice(
                            tr("Open a project folder first to bind this flow to it"),
                            true,
                            cx,
                        ),
                    }
                },
            ))
            .children(folder.map(|folder| readonly_kv(tr("Folder"), &folder, ui)))
    }

    fn current_project_scope(&self) -> Option<FlowScope> {
        let path = self.project_root.clone()?;
        let project_id = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .filter(|name| !name.is_empty())
            .unwrap_or_else(|| "project".to_string());
        Some(FlowScope::Project { project_id, path })
    }

    fn dry_run_section(
        &self,
        busy: bool,
        report: Option<&DryRunReport>,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> Div {
        insp_section(tr("Test run"), ui)
            .child(insp_hint(
                tr("Simulates the flow without sending external messages"),
                ui,
            ))
            .child(insp_field(
                tr("Sample event text"),
                self.dry_run_input.clone(),
                ui,
            ))
            .child(div().flex().child(if busy {
                ui::busy_button("dry-run-insp", Some(tr("Running…").into()), false, ui)
                    .into_any_element()
            } else {
                ui::text_icon_button("dry-run-insp", IconName::Play, tr("Check"), ui)
                    .on_click(cx.listener(|this, _, _, cx| this.trigger_dry_run(cx)))
                    .into_any_element()
            }))
            .children(report.map(|report| dry_run_report(report, ui)))
    }
}

/// How the last test went: the result, the agent, the draft it would send.
fn dry_run_report(report: &DryRunReport, ui: UiColors) -> Div {
    let color = match report.status {
        RunStatus::Completed => ui.success,
        RunStatus::Paused => ui.warning,
        RunStatus::Failed => ui.error,
        _ => ui.info,
    };
    let mut result = vec![run_status_label(&report.status).to_string()];
    result.extend(
        report
            .selected_agent
            .as_ref()
            .map(|agent| trf("Agent: {0}", &[&agent.as_str()])),
    );
    div()
        .p(px(10.))
        .flex()
        .flex_col()
        .gap(px(6.))
        .rounded(px(ui::RADIUS_SM))
        .border_1()
        .border_color(ui.input_border)
        .text_size(px(theme::TEXT_SM + 0.5))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(7.))
                .text_color(color)
                .child(div().flex_none().size(px(7.)).rounded_full().bg(color))
                .child(div().min_w_0().truncate().child(result.join(" · ")))
                .when(report.tainted_by_foreign_text, |row| {
                    row.child(ui::tag(tr("Foreign text"), ui))
                }),
        )
        .child(
            div()
                .line_height(px(17.))
                .child(localized_run_summary(&report.summary)),
        )
        .children(report.pause_reason.as_ref().map(|reason| {
            div()
                .text_color(ui.warning)
                .child(pause_reason_label(reason))
        }))
        .children(report.simulated_approvals.first().map(|approval| {
            div()
                .p(px(8.))
                .rounded(px(ui::RADIUS_XS))
                .bg(ui.input_background)
                .line_height(px(17.))
                .child(approval.draft_text.clone())
        }))
}
