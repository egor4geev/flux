use flux_flow::{
    AgentSelection, ApprovalMode, Flow, FluxOpConfig, NodeId, NodeKind, SandboxProfile,
    TIMER_CRON_TRIGGER, TIMER_PLUGIN_ID,
};
use gpui::{App, Context};
use serde_json::{Map, Value};

use crate::ui::editor::{
    FlowsView, PausePolicyChoice, apply_reserve_override, build_condition_from_editors,
    collect_params_json, parse_quiet_hours, reconcile_agent_branch_edges, split_csv,
};

impl FlowsView {
    pub(in crate::ui) fn on_form_edited(&mut self, cx: &mut Context<Self>) {
        if self.loading_form {
            return;
        }
        let Some(base) = self.current_flow(cx) else {
            return;
        };
        let preview = self.build_updated_flow(&base, cx);
        self.dirty = preview != base;
        if self.dirty
            && self.form_approval_mode == ApprovalMode::FullAutonomy
            && !preview.is_full_autonomy_valid()
        {
            self.form_approval_mode = ApprovalMode::RequireApproval;
            self.autonomy_revoked_notice = true;
        }
        cx.notify();
    }

    pub(super) fn build_updated_flow(&self, base: &Flow, cx: &App) -> Flow {
        let mut flow = base.clone();
        let name = self.name_input.read(cx).text().trim().to_string();
        if !name.is_empty() {
            flow.name = name;
        }
        flow.scope = self.form_scope.clone();

        struct AgentBranchChange {
            node_id: NodeId,
            old_branches: Vec<String>,
            old_default: String,
            new_branches: Vec<String>,
            new_default: String,
        }
        let mut agent_branch_reconcile: Option<AgentBranchChange> = None;
        if let Some(target_id) = &self.selected_node
            && let Some(node) = flow.nodes.iter_mut().find(|n| &n.id == target_id)
        {
            let title = self.node_title_input.read(cx).text().trim().to_string();
            if !title.is_empty() {
                node.title = title;
            }
            match &mut node.kind {
                NodeKind::Trigger(cfg) => {
                    if !self.form_trigger_id.is_empty() {
                        cfg.trigger_id = self.form_trigger_id.clone();
                    }
                    cfg.filter_self = self.form_filter_self;
                    if PausePolicyChoice::from_policy(cfg.pause_policy) != self.form_pause_policy {
                        cfg.pause_policy = self.form_pause_policy.to_policy();
                    }
                    if let Ok(mins) = self
                        .trigger_stale_mins_input
                        .read(cx)
                        .text()
                        .trim()
                        .parse::<u64>()
                    {
                        cfg.stale_after_secs = mins.saturating_mul(60);
                    }
                    let coal = self
                        .trigger_coalesce_input
                        .read(cx)
                        .text()
                        .trim()
                        .to_string();
                    cfg.coalesce_key_path = (!coal.is_empty()).then_some(coal);
                    if cfg.plugin_id == TIMER_PLUGIN_ID {
                        if cfg.trigger_id == TIMER_CRON_TRIGGER {
                            let expr = self.timer_cron_input.read(cx).text().trim().to_string();
                            cfg.settings = serde_json::json!({ "cron": expr });
                        } else {
                            let mins = self
                                .timer_interval_input
                                .read(cx)
                                .text()
                                .trim()
                                .parse::<u64>()
                                .unwrap_or(60)
                                .clamp(1, 10_080);
                            cfg.settings = serde_json::json!({ "interval_mins": mins });
                        }
                    } else if !self.trigger_params.is_empty() {
                        cfg.settings = collect_params_json(&self.trigger_params, cx);
                    } else {
                        let raw = self.trigger_settings_json_input.read(cx).text();
                        let trimmed = raw.trim();
                        if trimmed.is_empty() {
                            cfg.settings = Value::Object(Map::new());
                        } else if let Ok(val) = serde_json::from_str::<Value>(trimmed) {
                            cfg.settings = val;
                        }
                    }
                }
                NodeKind::Guard(cfg) => {
                    if let Ok(v) = self.cooldown_input.read(cx).text().trim().parse::<u64>() {
                        cfg.cooldown_secs = v;
                    }
                    if let Ok(v) = self.streak_input.read(cx).text().trim().parse::<u32>() {
                        cfg.max_streak = v;
                    }
                    cfg.allow_targets = split_csv(&self.allow_targets_input.read(cx).text());
                    cfg.deny_targets = split_csv(&self.deny_targets_input.read(cx).text());
                    let qs = self.quiet_start_input.read(cx).text();
                    let qe = self.quiet_end_input.read(cx).text();
                    if qs.trim().is_empty() && qe.trim().is_empty() {
                        cfg.quiet_hours = None;
                    } else if let Some(qh) = parse_quiet_hours(&qs, &qe) {
                        cfg.quiet_hours = Some(qh);
                    }
                    cfg.condition =
                        build_condition_from_editors(&self.cond_mode, &self.cond_rules, cx);
                }
                NodeKind::QuotaRouter(cfg) => {
                    cfg.keep_awake = self.form_keep_awake;
                    let reserve_text = self.reserve_5h_input.read(cx).text();
                    let mut agents = self.form_agents.clone();
                    apply_reserve_override(
                        &mut agents,
                        &reserve_text,
                        &self.form_reserve_5h_initial,
                    );
                    if !agents.is_empty() {
                        cfg.agents = agents;
                    }
                }
                NodeKind::Agent(cfg) => {
                    cfg.prompt = self.prompt_input.read(cx).text();
                    cfg.agent = self.form_agent_selection.clone();
                    // Models are the agent's own: with the router choosing, only a class
                    // («Fast», «Strong») and a common effort.
                    let specific = matches!(cfg.agent, AgentSelection::Specific { .. });
                    cfg.model = self
                        .form_model
                        .clone()
                        .filter(|model| specific || crate::models::is_model_class(model));
                    cfg.effort = self.form_effort.clone();
                    cfg.sandbox = self.form_sandbox;
                    cfg.allow_git_push =
                        cfg.sandbox == SandboxProfile::WorktreeCode && self.form_allow_git_push;
                    let protected = split_csv(&self.agent_protected_branches_input.read(cx).text());
                    if !protected.is_empty() {
                        cfg.protected_branches = protected;
                    }
                    cfg.reuse_session = self.form_reuse_session;
                    if let Ok(turns) = self
                        .agent_max_turns_input
                        .read(cx)
                        .text()
                        .trim()
                        .parse::<u32>()
                    {
                        cfg.max_turns = turns.clamp(1, 50);
                    }
                    if let Ok(secs) = self
                        .agent_timeout_input
                        .read(cx)
                        .text()
                        .trim()
                        .parse::<u64>()
                    {
                        cfg.timeout_secs = secs.clamp(10, 1800);
                    }
                    let old_branches = cfg.branches.clone();
                    let old_default = cfg.default_port.clone();
                    cfg.branches = self.form_branches.clone();
                    cfg.default_port = if cfg.branches.is_empty() {
                        "done".to_string()
                    } else if cfg.branches.contains(&self.form_default_port) {
                        self.form_default_port.clone()
                    } else {
                        cfg.branches[0].clone()
                    };
                    if old_branches != cfg.branches || old_default != cfg.default_port {
                        agent_branch_reconcile = Some(AgentBranchChange {
                            node_id: target_id.clone(),
                            old_branches,
                            old_default,
                            new_branches: cfg.branches.clone(),
                            new_default: cfg.default_port.clone(),
                        });
                    }
                }
                NodeKind::Approval(cfg) => {
                    cfg.mode = self.form_approval_mode;
                    cfg.title_template = self.approval_title_input.read(cx).text();
                    cfg.channel_template = self.approval_channel_input.read(cx).text();
                    cfg.target_template = self.approval_target_input.read(cx).text();
                    cfg.body_template = self.approval_body_input.read(cx).text();
                    cfg.allow_edit = self.form_allow_edit;
                }
                NodeKind::PluginAction(cfg) => {
                    if cfg.write {
                        cfg.approval = self.form_approval_mode;
                    }
                    if let Some((target, channel)) = &self.form_action_templates {
                        cfg.target_template = target.clone();
                        cfg.channel_template = channel.clone();
                    }
                    if !self.action_raw_json_mode && !self.action_params.is_empty() {
                        cfg.arguments_template = collect_params_json(&self.action_params, cx);
                    } else {
                        let raw = self.action_raw_json_input.read(cx).text();
                        let trimmed = raw.trim();
                        if let Ok(val) = serde_json::from_str::<Value>(trimmed) {
                            cfg.arguments_template = val;
                        }
                    }
                }
                NodeKind::FluxOp(op) => match op {
                    FluxOpConfig::Notify {
                        title_template,
                        body_template,
                        also_remote,
                    } => {
                        *title_template = self.fluxop_primary_input.read(cx).text();
                        *body_template = self.fluxop_secondary_input.read(cx).text();
                        *also_remote = self.fluxop_bool_flag;
                    }
                    FluxOpConfig::ProjectCheck {
                        command,
                        timeout_secs,
                    } => {
                        *command = self.fluxop_primary_input.read(cx).text();
                        if let Ok(s) = self
                            .fluxop_secondary_input
                            .read(cx)
                            .text()
                            .trim()
                            .parse::<u64>()
                        {
                            *timeout_secs = s.clamp(5, 3600);
                        }
                    }
                    FluxOpConfig::GitWorktree {
                        branch_template,
                        cleanup_on_finish,
                    } => {
                        *branch_template = self.fluxop_primary_input.read(cx).text();
                        *cleanup_on_finish = self.fluxop_bool_flag;
                    }
                    FluxOpConfig::RouteProjectGroup => {}
                },
            }
        }

        if let Some(change) = agent_branch_reconcile {
            reconcile_agent_branch_edges(
                &mut flow,
                &change.node_id,
                &change.old_branches,
                &change.old_default,
                &change.new_branches,
                &change.new_default,
            );
        }

        // Hidden chats picked in the form, while still bound (`FlowsModel::save_flow` settles the
        // rest).
        for id in &self.form_private_picks {
            if flow.binds_target(id) && !flow.private_targets.contains(id) {
                flow.private_targets.push(id.clone());
            }
        }

        // Keep flow-wide autonomy confirmation aligned across Approval & write PluginAction nodes.
        if self.form_approval_mode == ApprovalMode::FullAutonomy {
            for node in &mut flow.nodes {
                match &mut node.kind {
                    NodeKind::Approval(cfg) => cfg.mode = ApprovalMode::FullAutonomy,
                    NodeKind::PluginAction(cfg) if cfg.write => {
                        cfg.approval = ApprovalMode::FullAutonomy;
                    }
                    _ => {}
                }
            }
        }
        flow
    }

    pub(in crate::ui) fn save_current(&mut self, confirm_autonomy: bool, cx: &mut Context<Self>) {
        let Some(model) = self.model(cx) else {
            return;
        };
        let Some(base) = self.current_flow(cx) else {
            return;
        };
        let mut updated = self.build_updated_flow(&base, cx);
        if confirm_autonomy {
            updated.confirm_full_autonomy();
            self.autonomy_revoked_notice = false;
        } else if updated.revoke_if_autonomy_invalid() {
            self.form_approval_mode = ApprovalMode::RequireApproval;
            self.autonomy_revoked_notice = true;
        }
        if updated != base {
            self.push_undo_snapshot(updated.id.clone(), base);
        }
        if let Some(nid) = self.selected_node.clone()
            && let Some(node) = updated.node(&nid)
            && let NodeKind::QuotaRouter(cfg) = &node.kind
        {
            self.form_agents = cfg.agents.clone();
            if let Some(first) = cfg.agents.first() {
                self.form_reserve_5h_initial = first.reserve_5h_pct.to_string();
            }
        }
        self.dirty = false;
        model.update(cx, |m, cx| m.save_flow(updated, cx));
        cx.notify();
    }
}
