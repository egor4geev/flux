use std::collections::HashMap;

use flux_flow::{ApprovalMode, Flow, FlowId, NodeKind, PluginActionConfig};
use gpui::{App, Context, Window};

use crate::model::issues::{FlowIssue, flow_issues};
use crate::templates::{TemplateKind, copy_flow, create_blank_flow, create_template_flow};
use crate::ui::editor::FlowsView;
use crate::view::catalog::{self, load_tool_schema_properties};
use flux_base::dialog::Dialog;
use flux_base::i18n::tr;
use flux_base::icons::IconName;

impl FlowsView {
    pub(in crate::ui) fn create_template(&mut self, kind: TemplateKind, cx: &mut Context<Self>) {
        let agent_ids: Vec<String> = flux_base::agent_registry::enabled_factories(cx)
            .into_iter()
            .map(|f| f.descriptor().id.as_str().to_string())
            .collect();
        let project = self.project_root.clone();
        self.add_flow(cx, |existing| {
            create_template_flow(kind, existing, project, &agent_ids)
        });
    }

    pub(in crate::ui) fn create_blank(&mut self, cx: &mut Context<Self>) {
        let project = self.project_root.clone();
        self.add_flow(cx, |existing| create_blank_flow(existing, project));
    }

    /// A copy of the flow under a name of its own: turned off, its autonomy not confirmed.
    pub(in crate::ui) fn duplicate_flow(&mut self, flow_id: &FlowId, cx: &mut Context<Self>) {
        let source = self.model(cx).and_then(|model| {
            let flows = &model.read(cx).snapshot().flows;
            flows.iter().find(|flow| &flow.id == flow_id).cloned()
        });
        if let Some(source) = source {
            self.add_flow(cx, |existing| copy_flow(source, existing));
        }
    }

    pub(in crate::ui) fn rename_flow(
        &mut self,
        flow_id: &FlowId,
        name: String,
        cx: &mut Context<Self>,
    ) {
        if self.dirty {
            self.save_current(false, cx);
        }
        let Some(model) = self.model(cx) else {
            return;
        };
        let flow = model
            .read(cx)
            .snapshot()
            .flows
            .iter()
            .find(|flow| &flow.id == flow_id)
            .cloned();
        let Some(mut flow) = flow else {
            return;
        };
        flow.name = name;
        if self.selected_flow.as_ref() == Some(flow_id) {
            self.load_flow_header(&flow, cx);
        }
        model.update(cx, |model, cx| model.save_flow(flow, cx));
        cx.notify();
    }

    /// Saves the flow `make` builds (it gets the ids already taken) and opens it.
    fn add_flow(&mut self, cx: &mut Context<Self>, make: impl FnOnce(&[FlowId]) -> Flow) {
        if self.dirty {
            self.save_current(false, cx);
        }
        let Some(model) = self.model(cx) else {
            return;
        };
        let existing: Vec<FlowId> = model
            .read(cx)
            .snapshot()
            .flows
            .iter()
            .map(|f| f.id.clone())
            .collect();
        let flow = make(&existing);
        self.selected_flow = Some(flow.id.clone());
        self.loaded_flow = None;
        self.selected_node = None;
        self.reset_canvas_selection();
        self.inspector_open = false;
        self.issues_open = false;
        self.highlighted_run = None;
        self.dirty = false;
        self.measured_heights.borrow_mut().clear();
        self.needs_fit = true;
        model.update(cx, |m, cx| m.save_flow(flow, cx));
        cx.notify();
    }

    /// Turns a flow on or off. One that can't run as it is stays off: what to fix is shown.
    pub(in crate::ui) fn set_flow_on(
        &mut self,
        flow_id: &FlowId,
        on: bool,
        cx: &mut Context<Self>,
    ) {
        let Some(model) = self.model(cx) else {
            return;
        };
        if on {
            let flow = model
                .read(cx)
                .snapshot()
                .flows
                .iter()
                .find(|flow| &flow.id == flow_id)
                .cloned();
            let stuck = flow.is_some_and(|flow| {
                self.flow_issues(&flow, cx)
                    .iter()
                    .any(|issue| issue.blocks_start())
            });
            if stuck {
                self.select_flow(flow_id.clone(), cx);
                self.issues_open = true;
                self.show_notice(tr("Fix this before turning the flow on"), true, cx);
                return;
            }
        }
        model.update(cx, |model, cx| {
            model.set_flow_enabled(flow_id.clone(), on, cx)
        });
    }

    /// What to fix in `flow` ([`flow_issues`]) with the plugins as they are now.
    pub(in crate::ui) fn flow_issues(&self, flow: &Flow, cx: &App) -> Vec<FlowIssue> {
        let plugins = self
            .model(cx)
            .map_or(0, |m| m.read(cx).plugin_entries_gen());
        let running: Vec<String> = catalog::installed_plugin_entries(cx)
            .iter()
            .map(|entry| entry.id().to_string())
            .collect();
        flow_issues(
            flow,
            // Before the plugins are read none of them is known to be off.
            |id| {
                (plugins > 0 && !running.iter().any(|on| on == id))
                    .then(|| catalog::plugin_display_name(id, cx))
            },
            |action, field| self.is_required_field(action, field, plugins, cx),
        )
    }

    fn is_required_field(
        &self,
        action: &PluginActionConfig,
        field: &str,
        plugins: u64,
        cx: &App,
    ) -> bool {
        let mut known = self.required_fields.borrow_mut();
        if known.0 != plugins {
            *known = (plugins, HashMap::new());
        }
        known
            .1
            .entry((action.plugin_id.clone(), action.tool_name.clone()))
            .or_insert_with(|| {
                load_tool_schema_properties(&action.plugin_id, &action.tool_name, cx)
                    .into_iter()
                    .filter(|property| property.required)
                    .map(|property| property.name)
                    .collect()
            })
            .iter()
            .any(|name| name == field)
    }

    pub(in crate::ui) fn request_delete_selected(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(flow_id) = self.selected_flow.clone() {
            self.request_delete_flow(flow_id, window, cx);
        }
    }

    /// Turns off Full Autonomy immediately on disk without saving unrelated unsaved form edits.
    pub(in crate::ui) fn revoke_full_autonomy_now(&mut self, cx: &mut Context<Self>) {
        self.autonomy_revoked_notice = false;
        self.form_approval_mode = ApprovalMode::RequireApproval;
        let Some(model) = self.model(cx) else {
            return;
        };
        let Some(mut base) = self.current_flow(cx) else {
            return;
        };
        for node in &mut base.nodes {
            match &mut node.kind {
                NodeKind::Approval(cfg) => cfg.mode = ApprovalMode::RequireApproval,
                NodeKind::PluginAction(cfg) if cfg.write => {
                    cfg.approval = ApprovalMode::RequireApproval;
                }
                _ => {}
            }
        }
        base.revoke_full_autonomy();
        model.update(cx, |m, cx| m.save_flow(base, cx));
        cx.notify();
    }

    pub(in crate::ui) fn request_full_autonomy(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(target_flow_id) = self.selected_flow.clone() else {
            return;
        };
        let answer = Dialog::warning(tr("Enable Full Autonomy for this flow?"))
            .message(tr(
                "Replies across all approval and send blocks in this flow will be sent without asking for confirmation each time. Flux still enforces strict safety rules:",
            ))
            .point(
                IconName::Shield,
                tr("Autonomous replies can only target the exact chat or task that triggered the flow."),
                false,
            )
            .point(
                IconName::Warning,
                tr("Any edit to prompt, trigger, or target settings revokes full autonomy until confirmed again."),
                true,
            )
            .point(
                IconName::Stop,
                tr("You can stop all automations immediately at any time with “Stop All”."),
                false,
            )
            .danger(tr("Enable Full Autonomy"))
            .cancel(tr("Cancel"))
            .show(window, cx);
        cx.spawn(async move |this, cx| {
            if answer.await == Some(0) {
                let _ = this.update(cx, |this, cx| {
                    if this.selected_flow.as_ref() != Some(&target_flow_id) {
                        return;
                    }
                    this.form_approval_mode = ApprovalMode::FullAutonomy;
                    this.save_current(true, cx);
                });
            }
        })
        .detach();
    }
}
