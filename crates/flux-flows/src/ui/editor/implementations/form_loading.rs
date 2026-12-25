use flux_flow::{ApprovalMode, Flow, FluxOpConfig, NodeId, NodeKind, TIMER_PLUGIN_ID};
use gpui::Context;
use serde_json::Value;

use crate::ui::editor::{FlowsView, PausePolicyChoice};
use crate::view::catalog::{load_tool_schema_properties, load_trigger_schema_properties};

impl FlowsView {
    // --- Per-Node Inspector Loading & Saving ---

    pub(in crate::ui) fn load_flow_header(&mut self, flow: &Flow, cx: &mut Context<Self>) {
        self.loading_form = true;
        self.loaded_flow = Some(flow.id.clone());
        self.autonomy_revoked_notice = false;
        self.form_scope = flow.scope.clone();
        self.name_input
            .update(cx, |input, cx| input.set_text(&flow.name, cx));
        self.form_approval_mode = if flow.is_full_autonomy_valid() {
            ApprovalMode::FullAutonomy
        } else {
            ApprovalMode::RequireApproval
        };
        self.dirty = false;
        self.loading_form = false;
    }

    pub(super) fn load_selected_node_into_inspector(
        &mut self,
        flow: &Flow,
        node_id: &NodeId,
        cx: &mut Context<Self>,
    ) {
        let Some(node) = flow.node(node_id) else {
            return;
        };
        self.loading_form = true;
        self.form_scope = flow.scope.clone();
        self.name_input
            .update(cx, |i, cx| i.set_text(&flow.name, cx));
        self.node_title_input
            .update(cx, |i, cx| i.set_text(&node.title, cx));
        self.form_private_picks.clear();
        self.form_action_templates = None;
        self.target_picker = None;

        match &node.kind {
            NodeKind::Trigger(cfg) => {
                self.form_trigger_plugin = cfg.plugin_id.clone();
                self.form_trigger_id = cfg.trigger_id.clone();
                self.form_filter_self = cfg.filter_self;
                self.form_pause_policy = PausePolicyChoice::from_policy(cfg.pause_policy);
                let stale_mins = (cfg.stale_after_secs / 60).to_string();
                let coalesce = cfg.coalesce_key_path.clone().unwrap_or_default();
                let settings_json = if cfg.settings.is_null() {
                    "{}".to_string()
                } else {
                    serde_json::to_string(&cfg.settings).unwrap_or_else(|_| "{}".into())
                };
                self.trigger_stale_mins_input
                    .update(cx, |i, cx| i.set_text(&stale_mins, cx));
                self.trigger_coalesce_input
                    .update(cx, |i, cx| i.set_text(&coalesce, cx));
                self.trigger_settings_json_input
                    .update(cx, |i, cx| i.set_text(&settings_json, cx));
                if cfg.plugin_id == TIMER_PLUGIN_ID {
                    let mins = cfg
                        .settings
                        .get("interval_mins")
                        .and_then(Value::as_u64)
                        .unwrap_or(60)
                        .to_string();
                    let cron = cfg
                        .settings
                        .get("cron")
                        .and_then(Value::as_str)
                        .unwrap_or("0 9 * * 1-5")
                        .to_string();
                    self.timer_interval_input
                        .update(cx, |i, cx| i.set_text(&mins, cx));
                    self.timer_cron_input
                        .update(cx, |i, cx| i.set_text(&cron, cx));
                    self.trigger_params.clear();
                } else {
                    self.trigger_params = self.build_schema_param_editors(
                        load_trigger_schema_properties(&cfg.plugin_id, &cfg.trigger_id, cx),
                        &cfg.settings,
                        cx,
                    );
                }
                self.trigger_last_focused_param = None;
            }
            NodeKind::Guard(cfg) => {
                let cd = cfg.cooldown_secs.to_string();
                let st = cfg.max_streak.to_string();
                let allow = cfg.allow_targets.join(", ");
                let deny = cfg.deny_targets.join(", ");
                let (qs, qe) = match cfg.quiet_hours {
                    Some(q) => (
                        format!("{:02}:{:02}", q.start_hour, q.start_minute),
                        format!("{:02}:{:02}", q.end_hour, q.end_minute),
                    ),
                    None => (String::new(), String::new()),
                };
                self.cooldown_input.update(cx, |i, cx| i.set_text(&cd, cx));
                self.streak_input.update(cx, |i, cx| i.set_text(&st, cx));
                self.allow_targets_input
                    .update(cx, |i, cx| i.set_text(&allow, cx));
                self.deny_targets_input
                    .update(cx, |i, cx| i.set_text(&deny, cx));
                self.quiet_start_input
                    .update(cx, |i, cx| i.set_text(&qs, cx));
                self.quiet_end_input.update(cx, |i, cx| i.set_text(&qe, cx));
                self.load_condition_into_editors(cfg.condition.as_ref(), cx);
            }
            NodeKind::QuotaRouter(cfg) => {
                self.form_keep_awake = cfg.keep_awake;
                self.form_agents = cfg.agents.clone();
                let reserve = cfg
                    .agents
                    .first()
                    .map(|c| c.reserve_5h_pct.to_string())
                    .unwrap_or_else(|| "25".to_string());
                self.reserve_5h_input
                    .update(cx, |i, cx| i.set_text(&reserve, cx));
                self.form_reserve_5h_initial = reserve;
            }
            NodeKind::Agent(cfg) => {
                self.form_agent_selection = cfg.agent.clone();
                self.form_model = cfg.model.clone();
                self.form_effort = cfg.effort.clone();
                self.agent_choices.borrow_mut().clear();
                self.form_sandbox = cfg.sandbox;
                self.form_allow_git_push = cfg.allow_git_push;
                let protected = cfg.protected_branches.join(", ");
                self.agent_protected_branches_input
                    .update(cx, |i, cx| i.set_text(&protected, cx));
                self.form_reuse_session = cfg.reuse_session;
                self.form_branches = cfg.branches.clone();
                self.form_default_port = cfg.default_port.clone();
                let turns = cfg.max_turns.to_string();
                let timeout = cfg.timeout_secs.to_string();
                self.agent_max_turns_input
                    .update(cx, |i, cx| i.set_text(&turns, cx));
                self.agent_timeout_input
                    .update(cx, |i, cx| i.set_text(&timeout, cx));
                self.branch_add_input.update(cx, |i, cx| i.set_text("", cx));
                self.prompt_input
                    .update(cx, |i, cx| i.set_text(&cfg.prompt, cx));
            }
            NodeKind::Approval(cfg) => {
                self.form_approval_mode =
                    if cfg.mode == ApprovalMode::FullAutonomy && flow.is_full_autonomy_valid() {
                        ApprovalMode::FullAutonomy
                    } else {
                        ApprovalMode::RequireApproval
                    };
                self.form_allow_edit = cfg.allow_edit;
                self.approval_title_input
                    .update(cx, |i, cx| i.set_text(&cfg.title_template, cx));
                self.approval_channel_input
                    .update(cx, |i, cx| i.set_text(&cfg.channel_template, cx));
                self.approval_target_input
                    .update(cx, |i, cx| i.set_text(&cfg.target_template, cx));
                self.approval_body_input
                    .update(cx, |i, cx| i.set_text(&cfg.body_template, cx));
            }
            NodeKind::PluginAction(cfg) => {
                self.form_approval_mode = if cfg.approval == ApprovalMode::FullAutonomy
                    && flow.is_full_autonomy_valid()
                {
                    ApprovalMode::FullAutonomy
                } else {
                    ApprovalMode::RequireApproval
                };
                let raw_json = serde_json::to_string(&cfg.arguments_template)
                    .unwrap_or_else(|_| "{}".to_string());
                self.action_raw_json_input
                    .update(cx, |i, cx| i.set_text(&raw_json, cx));
                let schema_props = load_tool_schema_properties(&cfg.plugin_id, &cfg.tool_name, cx);
                self.action_params =
                    self.build_schema_param_editors(schema_props, &cfg.arguments_template, cx);
                self.action_raw_json_mode = self.action_params.is_empty();
                self.action_last_focused_param = None;
            }
            NodeKind::FluxOp(op) => match op {
                FluxOpConfig::Notify {
                    title_template,
                    body_template,
                    also_remote,
                } => {
                    self.fluxop_primary_input
                        .update(cx, |i, cx| i.set_text(title_template, cx));
                    self.fluxop_secondary_input
                        .update(cx, |i, cx| i.set_text(body_template, cx));
                    self.fluxop_bool_flag = *also_remote;
                }
                FluxOpConfig::ProjectCheck {
                    command,
                    timeout_secs,
                } => {
                    self.fluxop_primary_input
                        .update(cx, |i, cx| i.set_text(command, cx));
                    let t = timeout_secs.to_string();
                    self.fluxop_secondary_input
                        .update(cx, |i, cx| i.set_text(&t, cx));
                    self.fluxop_bool_flag = false;
                }
                FluxOpConfig::GitWorktree {
                    branch_template,
                    cleanup_on_finish,
                } => {
                    self.fluxop_primary_input
                        .update(cx, |i, cx| i.set_text(branch_template, cx));
                    self.fluxop_secondary_input
                        .update(cx, |i, cx| i.set_text("", cx));
                    self.fluxop_bool_flag = *cleanup_on_finish;
                }
                FluxOpConfig::RouteProjectGroup => {
                    self.fluxop_primary_input
                        .update(cx, |i, cx| i.set_text("", cx));
                    self.fluxop_secondary_input
                        .update(cx, |i, cx| i.set_text("", cx));
                    self.fluxop_bool_flag = false;
                }
            },
        }
        self.dirty = false;
        self.loading_form = false;
    }
}
