//! Full-content Automations workspace view without canvas (ADR-045, Part 2).
//!
//! Built directly inside the container layout that Part 3 will populate with the visual node canvas:
//! - Top header bar with global **Stop All** kill switch and status indicators.
//! - Left sidebar with configured flows, enable switches, template creation buttons, and 5h agent
//!   quota bars.
//! - Main structured template editor with inline **Dry Run** ("Тестовый прогон") and confirmation
//!   dialog gating Full Autonomy.
//! - Collapsible bottom **Pulse** ("Пульт") with 3 tabs: Approvals, Runs (with "Chat ↗"), and
//!   Queue & Digest ("While Flux was closed").

use std::collections::HashMap;
use std::path::PathBuf;
use std::time::SystemTime;

use flux_flow::model::DEFAULT_STALE_AFTER_SECS;
use flux_flow::{
    AgentCandidate, ApprovalMode, ApprovalResolution, ApprovalSummary, DryRunReport, Flow, FlowId,
    FlowScope, NodeKind, PausePolicy, QuietHours, RunLogEntry, RunStatus,
};
use gpui::{
    App, AppContext as _, Context, Entity, FocusHandle, Focusable, FontWeight, IntoElement,
    KeyBinding, Render, SharedString, Subscription, Window, actions, div, prelude::*, px,
};

use crate::claude::{self, LatestLimits, LimitLevel};
use crate::dialog::Dialog;
use crate::flow_service::{self, FlowsModel, digest_reason_label, pause_reason_label};
use crate::flow_templates::{TemplateKind, create_template_flow, trigger_choices_for_plugin};
use crate::i18n::{tr, trf, trn};
use crate::icons::{IconName, icon};
use crate::input::{InputEvent, TextInput};
use crate::prompt_input::{PromptInput, PromptInputEvent};
use crate::theme::{self, Theme, UiColors};
use crate::ui::{self, RADIUS_MD, RADIUS_SM, RADIUS_XS};

actions!(
    flows,
    [
        /// ⇧⌘2 (Windows: Alt+Shift+2): toggles the full-content Automations workspace mode.
        Toggle,
        /// Opens the Automations view without closing it if already open (notifications).
        Open,
    ]
);

/// Registers the Automations keyboard shortcuts (⇧⌘2 on US and Russian macOS layouts).
pub fn init(cx: &mut App) {
    crate::keymap::bind_keys(
        cx,
        [
            KeyBinding::new("cmd-shift-2", Toggle, Some("Workspace")),
            // macOS delivers ⇧⌘2 as cmd-@ on US layouts and cmd-" on Russian layouts.
            KeyBinding::new("cmd-@", Toggle, Some("Workspace")),
            KeyBinding::new("cmd-\"", Toggle, Some("Workspace")),
        ],
    );
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PulseTab {
    Approvals,
    Runs,
    Queue,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PausePolicyChoice {
    QueueAndRun,
    WaitUntilStale,
    DropWhilePaused,
}

impl PausePolicyChoice {
    fn from_policy(policy: PausePolicy) -> Self {
        match policy {
            PausePolicy::QueueAndRun => Self::QueueAndRun,
            PausePolicy::WaitUntilStaleThenDigest { .. } => Self::WaitUntilStale,
            PausePolicy::DropWhilePaused => Self::DropWhilePaused,
        }
    }

    fn to_policy(self) -> PausePolicy {
        match self {
            Self::QueueAndRun => PausePolicy::QueueAndRun,
            Self::WaitUntilStale => PausePolicy::WaitUntilStaleThenDigest {
                max_wait_secs: DEFAULT_STALE_AFTER_SECS,
            },
            Self::DropWhilePaused => PausePolicy::DropWhilePaused,
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::QueueAndRun => tr("Queue and run"),
            Self::WaitUntilStale => tr("Wait 30 min, then digest"),
            Self::DropWhilePaused => tr("Skip while paused"),
        }
    }
}

/// Per-window Automations UI observing the app-wide [`FlowsModel`].
pub struct FlowsView {
    focus_handle: FocusHandle,
    project_root: Option<PathBuf>,
    selected_flow: Option<FlowId>,
    loaded_flow: Option<FlowId>,
    loading_form: bool,
    dirty: bool,
    autonomy_revoked_notice: bool,
    pulse_open: bool,
    pulse_tab: PulseTab,
    // Structured form inputs for the selected flow.
    name_input: Entity<TextInput>,
    prompt_input: Entity<PromptInput>,
    cooldown_input: Entity<TextInput>,
    streak_input: Entity<TextInput>,
    allow_targets_input: Entity<TextInput>,
    quiet_start_input: Entity<TextInput>,
    quiet_end_input: Entity<TextInput>,
    reserve_5h_input: Entity<TextInput>,
    dry_run_input: Entity<TextInput>,
    // Structured non-text form state.
    form_trigger_plugin: String,
    form_trigger_id: String,
    form_filter_self: bool,
    form_pause_policy: PausePolicyChoice,
    form_keep_awake: bool,
    form_agents: Vec<AgentCandidate>,
    form_approval_mode: ApprovalMode,
    form_action_label: String,
    // Inline draft editors per pending approval id.
    draft_edits: HashMap<String, Entity<TextInput>>,
    _subs: Vec<Subscription>,
}

impl Focusable for FlowsView {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl FlowsView {
    pub fn new(project_root: Option<PathBuf>, cx: &mut Context<Self>) -> Self {
        let name_input = cx.new(|cx| TextInput::new(tr("Flow name"), cx));
        let prompt_input = cx.new(|cx| PromptInput::new(tr("Instructions for the agent…"), cx));
        let cooldown_input = cx.new(|cx| TextInput::new("60", cx));
        let streak_input = cx.new(|cx| TextInput::new("3", cx));
        let allow_targets_input =
            cx.new(|cx| TextInput::new(tr("All allowed (comma-separated)"), cx));
        let quiet_start_input = cx.new(|cx| TextInput::new("23:00", cx));
        let quiet_end_input = cx.new(|cx| TextInput::new("09:00", cx));
        let reserve_5h_input = cx.new(|cx| TextInput::new("25", cx));
        let dry_run_input =
            cx.new(|cx| TextInput::new(tr("Sample message for Dry Run (optional)"), cx));

        let mut subs = Vec::new();
        for input in [
            &name_input,
            &cooldown_input,
            &streak_input,
            &allow_targets_input,
            &quiet_start_input,
            &quiet_end_input,
            &reserve_5h_input,
        ] {
            subs.push(cx.subscribe(input, |this, _, _: &InputEvent, cx| {
                this.on_form_edited(cx);
            }));
        }
        subs.push(
            cx.subscribe(&prompt_input, |this, _, event: &PromptInputEvent, cx| {
                if matches!(event, PromptInputEvent::Changed) {
                    this.on_form_edited(cx);
                }
            }),
        );
        subs.push(cx.observe_global::<LatestLimits>(|_, cx| cx.notify()));
        if let Some(model) = flow_service::global(cx) {
            subs.push(cx.observe(&model, |this, _, cx| {
                this.sync_from_model(cx);
                cx.notify();
            }));
        }

        let mut view = Self {
            focus_handle: cx.focus_handle(),
            project_root,
            selected_flow: None,
            loaded_flow: None,
            loading_form: false,
            dirty: false,
            autonomy_revoked_notice: false,
            pulse_open: true,
            pulse_tab: PulseTab::Approvals,
            name_input,
            prompt_input,
            cooldown_input,
            streak_input,
            allow_targets_input,
            quiet_start_input,
            quiet_end_input,
            reserve_5h_input,
            dry_run_input,
            form_trigger_plugin: String::new(),
            form_trigger_id: String::new(),
            form_filter_self: true,
            form_pause_policy: PausePolicyChoice::QueueAndRun,
            form_keep_awake: false,
            form_agents: Vec::new(),
            form_approval_mode: ApprovalMode::RequireApproval,
            form_action_label: String::new(),
            draft_edits: HashMap::new(),
            _subs: subs,
        };
        view.sync_from_model(cx);
        view
    }

    pub fn set_project_root(&mut self, root: Option<PathBuf>) {
        self.project_root = root;
    }

    pub fn focus(&self, window: &mut Window) {
        self.focus_handle.focus(window);
    }

    pub fn contains_focus(&self, window: &Window, cx: &App) -> bool {
        self.focus_handle.contains_focused(window, cx)
    }

    /// Scenario helper: creates a built-in template flow and optionally enables it.
    #[cfg(feature = "scenario")]
    pub fn scenario_create_template(
        &mut self,
        kind: TemplateKind,
        enable: bool,
        cx: &mut Context<Self>,
    ) -> Option<FlowId> {
        let model = flow_service::global(cx)?;
        let existing: Vec<FlowId> = model
            .read(cx)
            .snapshot()
            .flows
            .iter()
            .map(|f| f.id.clone())
            .collect();
        let agent_ids: Vec<String> = crate::agent_registry::enabled_factories(cx)
            .into_iter()
            .map(|f| f.descriptor().id.as_str().to_string())
            .collect();
        let mut flow = create_template_flow(kind, &existing, self.project_root.clone(), &agent_ids);
        flow.enabled = enable;
        let id = flow.id.clone();
        self.selected_flow = Some(id.clone());
        self.loaded_flow = None;
        self.dirty = false;
        self.autonomy_revoked_notice = false;
        model.update(cx, |m, cx| m.save_flow(flow, cx));
        cx.notify();
        Some(id)
    }

    fn model(&self, cx: &App) -> Option<Entity<FlowsModel>> {
        flow_service::global(cx)
    }

    fn sync_from_model(&mut self, cx: &mut Context<Self>) {
        let Some(model) = self.model(cx) else {
            return;
        };
        let (flows, approvals) = {
            let snap = model.read(cx).snapshot();
            (snap.flows.clone(), snap.pending_approvals.clone())
        };

        // Keep selection valid; default to first flow if none selected.
        let selected_valid = self
            .selected_flow
            .as_ref()
            .is_some_and(|id| flows.iter().any(|f| &f.id == id));
        if !selected_valid {
            self.selected_flow = flows.first().map(|f| f.id.clone());
            self.loaded_flow = None;
            self.dirty = false;
        }

        if let Some(selected_id) = &self.selected_flow
            && self.loaded_flow.as_ref() != Some(selected_id)
            && let Some(flow) = flows.iter().find(|f| &f.id == selected_id)
        {
            self.load_flow_into_form(flow, cx);
        }

        // Prune stale inline approval edit buffers and lazily populate new ones.
        let active_ids: Vec<String> = approvals.iter().map(|a| a.approval_id.clone()).collect();
        self.draft_edits.retain(|id, _| active_ids.contains(id));
        for approval in &approvals {
            if approval.allow_edit && !self.draft_edits.contains_key(&approval.approval_id) {
                let text = approval.draft_text.clone();
                let input = cx.new(|cx| {
                    let mut field = TextInput::new(tr("Draft text"), cx);
                    field.set_text(&text, cx);
                    field
                });
                self.draft_edits.insert(approval.approval_id.clone(), input);
            }
        }
    }

    fn select_flow(&mut self, id: FlowId, cx: &mut Context<Self>) {
        if self.selected_flow.as_ref() == Some(&id) {
            return;
        }
        self.selected_flow = Some(id.clone());
        self.loaded_flow = None;
        self.dirty = false;
        self.autonomy_revoked_notice = false;
        if let Some(model) = self.model(cx)
            && let Some(flow) = model
                .read(cx)
                .snapshot()
                .flows
                .iter()
                .find(|f| f.id == id)
                .cloned()
        {
            self.load_flow_into_form(&flow, cx);
        }
        cx.notify();
    }

    fn load_flow_into_form(&mut self, flow: &Flow, cx: &mut Context<Self>) {
        self.loading_form = true;
        self.loaded_flow = Some(flow.id.clone());
        self.autonomy_revoked_notice = false;
        self.name_input
            .update(cx, |input, cx| input.set_text(&flow.name, cx));

        let mut prompt = String::new();
        let mut cooldown = String::from("60");
        let mut streak = String::from("3");
        let mut allow_targets = String::new();
        let mut quiet_start = String::new();
        let mut quiet_end = String::new();
        let mut reserve_5h = String::from("25");
        self.form_trigger_plugin.clear();
        self.form_trigger_id.clear();
        self.form_filter_self = true;
        self.form_pause_policy = PausePolicyChoice::QueueAndRun;
        self.form_keep_awake = false;
        self.form_agents.clear();
        self.form_approval_mode = ApprovalMode::RequireApproval;
        self.form_action_label.clear();

        for node in &flow.nodes {
            match &node.kind {
                NodeKind::Trigger(cfg) => {
                    self.form_trigger_plugin = cfg.plugin_id.clone();
                    self.form_trigger_id = cfg.trigger_id.clone();
                    self.form_filter_self = cfg.filter_self;
                    self.form_pause_policy = PausePolicyChoice::from_policy(cfg.pause_policy);
                }
                NodeKind::Guard(cfg) => {
                    cooldown = cfg.cooldown_secs.to_string();
                    streak = cfg.max_streak.to_string();
                    allow_targets = cfg.allow_targets.join(", ");
                    if let Some(q) = cfg.quiet_hours {
                        quiet_start = format!("{:02}:{:02}", q.start_hour, q.start_minute);
                        quiet_end = format!("{:02}:{:02}", q.end_hour, q.end_minute);
                    }
                }
                NodeKind::QuotaRouter(cfg) => {
                    self.form_keep_awake = cfg.keep_awake;
                    self.form_agents = cfg.agents.clone();
                    if let Some(first) = cfg.agents.first() {
                        reserve_5h = first.reserve_5h_pct.to_string();
                    }
                }
                NodeKind::Agent(cfg) => {
                    prompt = cfg.prompt.clone();
                }
                NodeKind::Approval(cfg) => {
                    if cfg.mode == ApprovalMode::FullAutonomy && !flow.is_full_autonomy_valid() {
                        self.form_approval_mode = ApprovalMode::RequireApproval;
                        self.autonomy_revoked_notice = true;
                    } else {
                        self.form_approval_mode = cfg.mode;
                    }
                }
                NodeKind::PluginAction(cfg) => {
                    self.form_action_label = format!("{}::{}", cfg.plugin_id, cfg.tool_name);
                }
                NodeKind::FluxOp(_) => {}
            }
        }

        self.prompt_input
            .update(cx, |input, cx| input.set_text(&prompt, cx));
        self.cooldown_input
            .update(cx, |input, cx| input.set_text(&cooldown, cx));
        self.streak_input
            .update(cx, |input, cx| input.set_text(&streak, cx));
        self.allow_targets_input
            .update(cx, |input, cx| input.set_text(&allow_targets, cx));
        self.quiet_start_input
            .update(cx, |input, cx| input.set_text(&quiet_start, cx));
        self.quiet_end_input
            .update(cx, |input, cx| input.set_text(&quiet_end, cx));
        self.reserve_5h_input
            .update(cx, |input, cx| input.set_text(&reserve_5h, cx));
        self.dirty = false;
        self.loading_form = false;
    }

    fn on_form_edited(&mut self, cx: &mut Context<Self>) {
        if self.loading_form {
            return;
        }
        self.dirty = true;
        if self.form_approval_mode == ApprovalMode::FullAutonomy
            && let Some(selected) = self.selected_flow.as_ref()
            && let Some(model) = self.model(cx)
            && let Some(base) = model
                .read(cx)
                .snapshot()
                .flows
                .iter()
                .find(|f| &f.id == selected)
                .cloned()
        {
            let preview = self.build_updated_flow(&base, cx);
            if !preview.is_full_autonomy_valid() {
                self.form_approval_mode = ApprovalMode::RequireApproval;
                self.autonomy_revoked_notice = true;
            }
        }
        cx.notify();
    }

    fn build_updated_flow(&self, base: &Flow, cx: &App) -> Flow {
        let mut flow = base.clone();
        let name = self.name_input.read(cx).text().trim().to_string();
        if !name.is_empty() {
            flow.name = name;
        }
        let prompt = self.prompt_input.read(cx).text();
        let cooldown_secs = self
            .cooldown_input
            .read(cx)
            .text()
            .trim()
            .parse::<u64>()
            .unwrap_or(60);
        let max_streak = self
            .streak_input
            .read(cx)
            .text()
            .trim()
            .parse::<u32>()
            .unwrap_or(3);
        let allow_targets: Vec<String> = self
            .allow_targets_input
            .read(cx)
            .text()
            .split(',')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();
        let quiet_hours = parse_quiet_hours(
            &self.quiet_start_input.read(cx).text(),
            &self.quiet_end_input.read(cx).text(),
        );
        let reserve_5h = self
            .reserve_5h_input
            .read(cx)
            .text()
            .trim()
            .parse::<u8>()
            .unwrap_or(25)
            .min(95);

        let mut agents = self.form_agents.clone();
        for cand in &mut agents {
            cand.reserve_5h_pct = reserve_5h;
        }

        for node in &mut flow.nodes {
            match &mut node.kind {
                NodeKind::Trigger(cfg) => {
                    if !self.form_trigger_id.is_empty() {
                        cfg.trigger_id = self.form_trigger_id.clone();
                    }
                    cfg.filter_self = self.form_filter_self;
                    cfg.pause_policy = self.form_pause_policy.to_policy();
                }
                NodeKind::Guard(cfg) => {
                    cfg.cooldown_secs = cooldown_secs;
                    cfg.max_streak = max_streak;
                    cfg.allow_targets = allow_targets.clone();
                    cfg.quiet_hours = quiet_hours;
                }
                NodeKind::QuotaRouter(cfg) => {
                    cfg.keep_awake = self.form_keep_awake;
                    if !agents.is_empty() {
                        cfg.agents = agents.clone();
                    }
                }
                NodeKind::Agent(cfg) => {
                    cfg.prompt = prompt.clone();
                }
                NodeKind::Approval(cfg) => {
                    cfg.mode = self.form_approval_mode;
                }
                NodeKind::PluginAction(cfg) => {
                    cfg.approval = self.form_approval_mode;
                }
                NodeKind::FluxOp(_) => {}
            }
        }

        // Security invariant: editing security-relevant fields invalidates prior autonomy unless
        // explicitly confirmed via the confirmation dialog.
        if self.form_approval_mode == ApprovalMode::RequireApproval {
            flow.revoke_full_autonomy();
        }
        flow
    }

    fn save_current(&mut self, confirm_autonomy: bool, cx: &mut Context<Self>) {
        let Some(model) = self.model(cx) else {
            return;
        };
        let Some(selected) = self.selected_flow.clone() else {
            return;
        };
        let Some(base) = model
            .read(cx)
            .snapshot()
            .flows
            .iter()
            .find(|f| f.id == selected)
            .cloned()
        else {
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
        self.dirty = false;
        model.update(cx, |m, cx| m.save_flow(updated, cx));
        cx.notify();
    }

    fn create_template(&mut self, kind: TemplateKind, cx: &mut Context<Self>) {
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
        let agent_ids: Vec<String> = crate::agent_registry::enabled_factories(cx)
            .into_iter()
            .map(|f| f.descriptor().id.as_str().to_string())
            .collect();
        let flow = create_template_flow(kind, &existing, self.project_root.clone(), &agent_ids);
        let id = flow.id.clone();
        self.selected_flow = Some(id);
        self.loaded_flow = None;
        self.dirty = false;
        model.update(cx, |m, cx| m.save_flow(flow, cx));
        cx.notify();
    }

    fn request_delete_selected(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(model) = self.model(cx) else {
            return;
        };
        let Some(flow_id) = self.selected_flow.clone() else {
            return;
        };
        let flow_name = model
            .read(cx)
            .snapshot()
            .flows
            .iter()
            .find(|f| f.id == flow_id)
            .map_or_else(|| flow_id.0.clone(), |f| f.name.clone());
        let answer = Dialog::warning(trf("Delete flow “{0}”?", &[&flow_name]))
            .message(tr(
                "This removes the flow configuration, queued events, and offline digest items.",
            ))
            .danger(tr("Delete"))
            .cancel(tr("Cancel"))
            .show(window, cx);
        cx.spawn(async move |this, cx| {
            if answer.await == Some(0) {
                let _ = this.update(cx, |this, cx| {
                    if let Some(model) = this.model(cx) {
                        model.update(cx, |m, cx| m.delete_flow(flow_id, cx));
                    }
                });
            }
        })
        .detach();
    }

    fn request_full_autonomy(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let answer = Dialog::warning(tr("Enable Full Autonomy for this flow?"))
            .message(tr(
                "Replies will be sent without asking for confirmation each time. Flux still enforces strict safety rules:",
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
                    this.form_approval_mode = ApprovalMode::FullAutonomy;
                    this.save_current(true, cx);
                });
            }
        })
        .detach();
    }

    fn trigger_dry_run(&mut self, cx: &mut Context<Self>) {
        if self.dirty {
            self.save_current(false, cx);
        }
        let Some(model) = self.model(cx) else {
            return;
        };
        let Some(flow_id) = self.selected_flow.clone() else {
            return;
        };
        let sample = self.dry_run_input.read(cx).text();
        model.update(cx, |m, cx| m.run_dry_run(flow_id, sample, cx));
    }

    fn move_agent_up(&mut self, index: usize, cx: &mut Context<Self>) {
        if index > 0 && index < self.form_agents.len() {
            self.form_agents.swap(index - 1, index);
            self.on_form_edited(cx);
        }
    }

    // --- Rendering ---

    fn render_header(&self, ui: UiColors, cx: &mut Context<Self>) -> impl IntoElement {
        let (kill_switch, active_runs, paused_count, pending_count) = self
            .model(cx)
            .map(|m| {
                let snap = m.read(cx).snapshot();
                (
                    snap.kill_switch,
                    snap.active_runs,
                    snap.paused_queue.len(),
                    snap.pending_approvals.len(),
                )
            })
            .unwrap_or((false, 0, 0, 0));

        let status_pill = if kill_switch {
            Some((tr("All stopped").to_string(), ui.error))
        } else if active_runs > 0 {
            Some((trn(active_runs, "{n} running", "{n} running"), ui.accent))
        } else if pending_count > 0 {
            Some((
                trn(pending_count, "{n} approval", "{n} approvals"),
                ui.warning,
            ))
        } else if paused_count > 0 {
            Some((trn(paused_count, "{n} paused", "{n} paused"), ui.info))
        } else {
            Some((tr("Idle").to_string(), ui.dim))
        };

        div()
            .flex_none()
            .flex()
            .flex_col()
            .child(
                div()
                    .h(px(44.))
                    .px_4()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_3()
                    .border_b_1()
                    .border_color(ui.divider)
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .min_w_0()
                            .child(icon(IconName::Flows, ui.accent_text).size(px(16.)))
                            .child(
                                div()
                                    .text_size(px(theme::TEXT_LG))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(ui.foreground)
                                    .child(tr("Automations")),
                            )
                            .children(status_pill.map(|(text, color)| ui::badge(text, color))),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(if kill_switch {
                                ui::primary_button("resume-all-flows", tr("Resume All"), true, ui)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        if let Some(model) = this.model(cx) {
                                            model.update(cx, |m, cx| m.set_kill_switch(false, cx));
                                        }
                                    }))
                            } else {
                                div()
                                    .id("stop-all-flows")
                                    .flex_none()
                                    .h(px(ui::ICON_BUTTON_SIZE))
                                    .px(px(12.))
                                    .flex()
                                    .items_center()
                                    .gap_1p5()
                                    .rounded(px(RADIUS_SM))
                                    .border_1()
                                    .border_color(UiColors::tint(ui.error, 0.55))
                                    .bg(UiColors::tint(ui.error, 0.14))
                                    .text_size(px(theme::TEXT_SM))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(ui.error)
                                    .cursor_pointer()
                                    .hover(move |s| s.bg(UiColors::tint(ui.error, 0.24)))
                                    .child(icon(IconName::Stop, ui.error).size(px(13.)))
                                    .child(tr("Stop All"))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        if let Some(model) = this.model(cx) {
                                            model.update(cx, |m, cx| m.set_kill_switch(true, cx));
                                        }
                                    }))
                            }),
                    ),
            )
            .when(kill_switch, |col| {
                col.child(
                    div()
                        .px_4()
                        .py_2()
                        .bg(UiColors::tint(ui.error, 0.12))
                        .border_b_1()
                        .border_color(UiColors::tint(ui.error, 0.35))
                        .flex()
                        .items_center()
                        .gap_2()
                        .text_size(px(theme::TEXT_SM))
                        .text_color(ui.error)
                        .child(icon(IconName::Warning, ui.error).size(px(14.)))
                        .child(tr(
                            "Stop All is active: new triggers are ignored and queued runs are paused.",
                        )),
                )
            })
    }

    fn render_sidebar(&self, ui: UiColors, cx: &mut Context<Self>) -> impl IntoElement {
        let (flows, active_flow_ids, pending_approvals, paused_queue) = self
            .model(cx)
            .map(|m| {
                let s = m.read(cx).snapshot();
                (
                    s.flows.clone(),
                    s.active_flow_ids.clone(),
                    s.pending_approvals.clone(),
                    s.paused_queue.clone(),
                )
            })
            .unwrap_or_default();

        let selected_id = self.selected_flow.clone();

        div()
            .flex_none()
            .w(px(268.))
            .h_full()
            .flex()
            .flex_col()
            .border_r_1()
            .border_color(ui.divider)
            .child(
                div()
                    .p_3()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .border_b_1()
                    .border_color(ui.divider)
                    .child(ui::section_label(tr("New flow from template"), ui))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1p5()
                            .child(self.template_sidebar_button(
                                "new-template-telegram",
                                TemplateKind::TelegramResponder,
                                ui,
                                cx,
                            ))
                            .child(self.template_sidebar_button(
                                "new-template-tracker",
                                TemplateKind::TrackerSummon,
                                ui,
                                cx,
                            )),
                    ),
            )
            .child(
                div()
                    .id("flows-sidebar-list")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .p_2()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .px_2()
                            .py_1()
                            .child(ui::section_label(tr("Flows"), ui)),
                    )
                    .when(flows.is_empty(), |col| {
                        col.child(
                            div()
                                .px_2()
                                .py_3()
                                .text_size(px(theme::TEXT_SM))
                                .text_color(ui.text_muted)
                                .child(tr("No flows yet. Pick a template above to get started.")),
                        )
                    })
                    .children(flows.into_iter().map(|flow| {
                        let id = flow.id.clone();
                        let is_selected = selected_id.as_ref() == Some(&id);
                        let is_running = active_flow_ids.iter().any(|fid| fid == &id);
                        let is_paused = paused_queue.iter().any(|q| q.flow_id == id);
                        let pending = pending_approvals.iter().filter(|a| a.flow_id == id).count();
                        let dot_color = if is_running {
                            ui.accent
                        } else if is_paused {
                            ui.warning
                        } else if flow.enabled {
                            ui.success
                        } else {
                            ui.dim
                        };
                        let trigger_subtitle = flow
                            .nodes
                            .iter()
                            .find_map(|n| match &n.kind {
                                NodeKind::Trigger(t) => Some(format!(
                                    "{} · {}",
                                    plugin_short_name(&t.plugin_id),
                                    trigger_label(&t.trigger_id)
                                )),
                                _ => None,
                            })
                            .unwrap_or_default();
                        let enabled = flow.enabled;
                        let select_id = id.clone();
                        let toggle_id = id.clone();

                        div()
                            .id(SharedString::from(format!("flow-row-{}", id.0)))
                            .px_2()
                            .py_2()
                            .rounded(px(RADIUS_SM))
                            .flex()
                            .items_center()
                            .gap_2()
                            .cursor_pointer()
                            .when(is_selected, |row| row.bg(ui.list_selected))
                            .when(!is_selected, |row| row.hover(move |s| s.bg(ui.hover)))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.select_flow(select_id.clone(), cx);
                            }))
                            .child(div().flex_none().size(px(8.)).rounded(px(4.)).bg(dot_color))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .flex()
                                    .flex_col()
                                    .child(
                                        div()
                                            .truncate()
                                            .text_size(px(theme::TEXT_MD))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(ui.foreground)
                                            .child(flow.name),
                                    )
                                    .child(
                                        div()
                                            .truncate()
                                            .text_size(px(theme::TEXT_XS))
                                            .text_color(ui.text_muted)
                                            .child(trigger_subtitle),
                                    ),
                            )
                            .when(pending > 0, |row| {
                                row.child(ui::badge(pending.to_string(), ui.warning))
                            })
                            .child(
                                ui::switch(
                                    SharedString::from(format!("flow-enable-{}", id.0)),
                                    enabled,
                                    ui,
                                )
                                .on_click(cx.listener(
                                    move |this, _, _, cx| {
                                        cx.stop_propagation();
                                        if let Some(model) = this.model(cx) {
                                            model.update(cx, |m, cx| {
                                                m.set_flow_enabled(toggle_id.clone(), !enabled, cx);
                                            });
                                        }
                                    },
                                )),
                            )
                    })),
            )
            .child(self.render_quota_bars(ui, cx))
    }

    fn template_sidebar_button(
        &self,
        id: &'static str,
        kind: TemplateKind,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        div()
            .id(id)
            .px_2p5()
            .py_1p5()
            .rounded(px(RADIUS_SM))
            .border_1()
            .border_color(ui.input_border)
            .bg(ui.input_background)
            .flex()
            .items_center()
            .gap_2()
            .cursor_pointer()
            .hover(move |s| s.bg(ui.hover))
            .child(icon(IconName::Plus, ui.accent_text).size(px(13.)))
            .child(
                div()
                    .truncate()
                    .text_size(px(theme::TEXT_SM))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(ui.foreground)
                    .child(kind.title()),
            )
            .on_click(cx.listener(move |this, _, _, cx| this.create_template(kind, cx)))
    }

    fn render_quota_bars(&self, ui: UiColors, cx: &App) -> impl IntoElement {
        let factories = crate::agent_registry::enabled_factories(cx);
        let now = SystemTime::now();

        div()
            .flex_none()
            .p_3()
            .border_t_1()
            .border_color(ui.divider)
            .flex()
            .flex_col()
            .gap_2()
            .child(ui::section_label(tr("5-hour agent quotas"), ui))
            .when(factories.is_empty(), |col| {
                col.child(
                    div()
                        .text_size(px(theme::TEXT_XS))
                        .text_color(ui.text_muted)
                        .child(tr("No agents enabled in Settings.")),
                )
            })
            .children(factories.into_iter().map(|factory| {
                let desc = factory.descriptor();
                let id = desc.id.as_str();
                let limits = claude::limits_for(id, cx);
                let five_h = limits.and_then(|l| l.five_hour.as_ref());
                let pct = five_h.map(|w| claude::percent(w.utilization));
                let fill_color = match five_h.map(|w| claude::limit_level(w.utilization)) {
                    Some(LimitLevel::Critical) => ui.error,
                    Some(LimitLevel::Warning) => ui.warning,
                    _ => ui.accent,
                };
                let right_label = match five_h {
                    Some(w) => {
                        let used = format!("{}%", claude::percent(w.utilization));
                        let reset = claude::resets_in(w.resets_at, now);
                        if reset.is_empty() {
                            used
                        } else {
                            format!("{used} · {reset}")
                        }
                    }
                    None => tr("No data yet").to_string(),
                };
                let bar_fraction = pct.map_or(0.0, |p| (p as f32 / 100.0).clamp(0.0, 1.0));

                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .text_size(px(theme::TEXT_XS))
                            .child(
                                div()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(ui.foreground)
                                    .child(desc.name.clone()),
                            )
                            .child(div().text_color(ui.text_muted).child(right_label)),
                    )
                    .child(
                        div()
                            .w_full()
                            .h(px(4.))
                            .rounded(px(2.))
                            .bg(ui.divider)
                            .child(
                                div()
                                    .h_full()
                                    .w(gpui::relative(bar_fraction))
                                    .rounded(px(2.))
                                    .bg(fill_color),
                            ),
                    )
            }))
    }

    fn render_editor(&self, ui: UiColors, cx: &mut Context<Self>) -> impl IntoElement {
        let model = self.model(cx);
        let selected_flow = self.selected_flow.as_ref().and_then(|id| {
            model.as_ref().and_then(|m| {
                m.read(cx)
                    .snapshot()
                    .flows
                    .iter()
                    .find(|f| &f.id == id)
                    .cloned()
            })
        });
        let last_error = model
            .as_ref()
            .and_then(|m| m.read(cx).last_error().map(str::to_string));

        let Some(flow) = selected_flow else {
            return div()
                .id("flows-empty-state")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .p_6()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap_4()
                .child(icon(IconName::Flows, ui.accent_text).size(px(32.)))
                .child(
                    div()
                        .text_size(px(theme::TEXT_LG))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(ui.foreground)
                        .child(tr("Automate replies and routine checks")),
                )
                .child(
                    div()
                        .max_w(px(460.))
                        .text_size(px(theme::TEXT_MD))
                        .text_color(ui.text_muted)
                        .child(tr(
                            "Start from a safe read-only template. Every draft waits for your approval until you explicitly enable full autonomy.",
                        )),
                )
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .justify_center()
                        .gap_3()
                        .child(self.empty_template_card(
                            "empty-template-telegram",
                            TemplateKind::TelegramResponder,
                            ui,
                            cx,
                        ))
                        .child(self.empty_template_card(
                            "empty-template-tracker",
                            TemplateKind::TrackerSummon,
                            ui,
                            cx,
                        )),
                );
        };

        let dry_run_busy = model
            .as_ref()
            .is_some_and(|m| m.read(cx).is_dry_run_busy(&flow.id));
        let last_dry_run = model
            .as_ref()
            .and_then(|m| m.read(cx).last_dry_run(&flow.id).cloned());
        let autonomy_valid = flow.is_full_autonomy_valid();
        let scope_label = match &flow.scope {
            FlowScope::Global => tr("Global").to_string(),
            FlowScope::Project { project_id, .. } => project_id.clone(),
            FlowScope::ProjectGroup { group_id } => group_id.clone(),
        };
        let flow_id = flow.id.clone();
        let flow_enabled = flow.enabled;

        div()
            .id("flows-editor-scroll")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .p_4()
            .flex()
            .flex_col()
            .gap_4()
            .children(last_error.map(|err| {
                div()
                    .p_3()
                    .rounded(px(RADIUS_MD))
                    .border_1()
                    .border_color(UiColors::tint(ui.error, 0.45))
                    .bg(UiColors::tint(ui.error, 0.1))
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .text_size(px(theme::TEXT_SM))
                    .text_color(ui.error)
                    .child(err)
                    .child(
                        ui::icon_button("dismiss-flow-error", IconName::Close, ui).on_click(
                            cx.listener(|this, _, _, cx| {
                                if let Some(model) = this.model(cx) {
                                    model.update(cx, |m, cx| m.clear_error(cx));
                                }
                            }),
                        ),
                    )
            }))
            // Flow title & actions bar
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap_3()
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(240.))
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .flex()
                                    .flex_col()
                                    .child(self.name_input.clone()),
                            )
                            .child(ui::badge(scope_label, ui.info)),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                ui::switch("editor-flow-enabled", flow_enabled, ui).on_click(
                                    cx.listener(move |this, _, _, cx| {
                                        if let Some(model) = this.model(cx) {
                                            model.update(cx, |m, cx| {
                                                m.set_flow_enabled(
                                                    flow_id.clone(),
                                                    !flow_enabled,
                                                    cx,
                                                );
                                            });
                                        }
                                    }),
                                ),
                            )
                            .child(
                                ui::primary_button("save-flow", tr("Save"), self.dirty, ui).when(
                                    self.dirty,
                                    |btn| {
                                        btn.on_click(cx.listener(|this, _, _, cx| {
                                            this.save_current(false, cx);
                                        }))
                                    },
                                ),
                            )
                            .child(if dry_run_busy {
                                ui::busy_button(
                                    "dry-run-flow",
                                    Some(tr("Running…").into()),
                                    false,
                                    ui,
                                )
                            } else {
                                ui::text_button("dry-run-flow", tr("Dry Run"), false, ui).on_click(
                                    cx.listener(|this, _, _, cx| this.trigger_dry_run(cx)),
                                )
                            })
                            .child(
                                ui::icon_button("delete-flow", IconName::Trash, ui)
                                    .tooltip(ui::tooltip(tr("Delete flow"), None))
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.request_delete_selected(window, cx);
                                    })),
                            ),
                    ),
            )
            // Dry Run sample input + report card
            .child(self.render_dry_run_card(dry_run_busy, last_dry_run.as_ref(), ui, cx))
            // 1. Trigger section
            .child(self.render_trigger_section(ui, cx))
            // 2. Guard section (anti-loop, cooldown, quiet hours)
            .child(self.render_guard_section(ui, cx))
            // 3. Limits & Country (QuotaRouter)
            .child(self.render_quota_section(ui, cx))
            // 4. Agent Prompt section (Read-only badge)
            .child(self.render_agent_section(ui))
            // 5. Approval & Action section
            .child(self.render_approval_section(autonomy_valid, ui, cx))
    }

    fn empty_template_card(
        &self,
        id: &'static str,
        kind: TemplateKind,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        div()
            .id(id)
            .w(px(240.))
            .p_4()
            .rounded(px(RADIUS_MD))
            .border_1()
            .border_color(ui.island_border)
            .bg(ui.input_background)
            .flex()
            .flex_col()
            .gap_2()
            .cursor_pointer()
            .hover(move |s| s.bg(ui.hover).border_color(ui.accent))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(icon(IconName::Plus, ui.accent_text).size(px(14.)))
                    .child(
                        div()
                            .text_size(px(theme::TEXT_MD))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(ui.foreground)
                            .child(kind.title()),
                    ),
            )
            .child(
                div()
                    .text_size(px(theme::TEXT_SM))
                    .text_color(ui.text_muted)
                    .child(kind.subtitle()),
            )
            .on_click(cx.listener(move |this, _, _, cx| this.create_template(kind, cx)))
    }

    fn render_dry_run_card(
        &self,
        busy: bool,
        report: Option<&DryRunReport>,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        section_card(ui)
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(ui::section_label(tr("Dry Run"), ui))
                    .child(
                        div()
                            .text_size(px(theme::TEXT_XS))
                            .text_color(ui.text_muted)
                            .child(tr("Simulates the flow without sending external messages")),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .child(self.dry_run_input.clone()),
                    )
                    .child(if busy {
                        ui::busy_button("dry-run-inline", Some(tr("Running…").into()), false, ui)
                    } else {
                        ui::text_button("dry-run-inline", tr("Run test"), false, ui)
                            .on_click(cx.listener(|this, _, _, cx| this.trigger_dry_run(cx)))
                    }),
            )
            .children(report.map(|report| {
                let status_color = match report.status {
                    RunStatus::Completed => ui.success,
                    RunStatus::Paused => ui.warning,
                    RunStatus::Failed => ui.error,
                    _ => ui.info,
                };
                let draft_preview = report
                    .simulated_approvals
                    .first()
                    .map(|a| a.draft_text.clone());

                div()
                    .mt_1()
                    .p_3()
                    .rounded(px(RADIUS_SM))
                    .border_1()
                    .border_color(ui.divider)
                    .bg(ui.island)
                    .flex()
                    .flex_col()
                    .gap_1p5()
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap_2()
                            .child(ui::badge(run_status_label(&report.status), status_color))
                            .children(
                                report.selected_agent.as_ref().map(|a| {
                                    ui::badge(trf("Agent: {0}", &[&a.as_str()]), ui.accent)
                                }),
                            )
                            .when(report.tainted_by_foreign_text, |row| {
                                row.child(ui::badge(tr("Foreign text"), ui.warning))
                            }),
                    )
                    .child(
                        div()
                            .text_size(px(theme::TEXT_SM))
                            .text_color(ui.foreground)
                            .child(report.summary.clone()),
                    )
                    .children(report.pause_reason.as_ref().map(|reason| {
                        div()
                            .text_size(px(theme::TEXT_XS))
                            .text_color(ui.warning)
                            .child(pause_reason_label(reason))
                    }))
                    .children(draft_preview.map(|draft| {
                        div()
                            .p_2()
                            .rounded(px(RADIUS_XS))
                            .bg(ui.input_background)
                            .border_1()
                            .border_color(ui.input_border)
                            .text_size(px(theme::TEXT_SM))
                            .text_color(ui.foreground)
                            .child(draft)
                    }))
            }))
    }

    fn render_trigger_section(&self, ui: UiColors, cx: &mut Context<Self>) -> impl IntoElement {
        let choices = trigger_choices_for_plugin(&self.form_trigger_plugin);
        let filter_self = self.form_filter_self;

        section_card(ui)
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(ui::section_label(tr("Trigger"), ui))
                    .child(
                        div()
                            .text_size(px(theme::TEXT_XS))
                            .text_color(ui.text_muted)
                            .child(plugin_short_name(&self.form_trigger_plugin)),
                    ),
            )
            .when(!choices.is_empty(), |card| {
                card.child(div().flex().flex_wrap().gap_1p5().children(
                    choices.iter().enumerate().map(|(idx, &(id, _))| {
                        let active = self.form_trigger_id == id;
                        chip_button(("trigger-choice", idx), trigger_label(id), active, ui)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.form_trigger_id = id.to_string();
                                this.on_form_edited(cx);
                            }))
                    }),
                ))
            })
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_3()
                    .child(
                        div()
                            .text_size(px(theme::TEXT_SM))
                            .text_color(ui.foreground)
                            .child(tr("Ignore own messages (anti-loop)")),
                    )
                    .child(ui::switch("trigger-filter-self", filter_self, ui).on_click(
                        cx.listener(move |this, _, _, cx| {
                            this.form_filter_self = !filter_self;
                            this.on_form_edited(cx);
                        }),
                    )),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1p5()
                    .child(
                        div()
                            .text_size(px(theme::TEXT_XS))
                            .text_color(ui.text_muted)
                            .child(tr("When paused (limits, country, or quiet hours)")),
                    )
                    .child(
                        div().flex().flex_wrap().gap_1p5().children(
                            [
                                PausePolicyChoice::QueueAndRun,
                                PausePolicyChoice::WaitUntilStale,
                                PausePolicyChoice::DropWhilePaused,
                            ]
                            .into_iter()
                            .map(|choice| {
                                let active = self.form_pause_policy == choice;
                                chip_button(
                                    ("pause-policy", choice as usize),
                                    choice.label(),
                                    active,
                                    ui,
                                )
                                .on_click(cx.listener(
                                    move |this, _, _, cx| {
                                        this.form_pause_policy = choice;
                                        this.on_form_edited(cx);
                                    },
                                ))
                            }),
                        ),
                    ),
            )
    }

    fn render_guard_section(&self, ui: UiColors, _cx: &mut Context<Self>) -> impl IntoElement {
        section_card(ui)
            .child(ui::section_label(tr("Anti-loop & Quiet Hours"), ui))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_end()
                    .gap_3()
                    .child(labeled_field(
                        tr("Cooldown (sec)"),
                        self.cooldown_input.clone(),
                        175.,
                        ui,
                    ))
                    .child(labeled_field(
                        tr("Max consecutive replies"),
                        self.streak_input.clone(),
                        165.,
                        ui,
                    ))
                    .child(labeled_field(
                        tr("Quiet hours from"),
                        self.quiet_start_input.clone(),
                        120.,
                        ui,
                    ))
                    .child(labeled_field(
                        tr("to"),
                        self.quiet_end_input.clone(),
                        120.,
                        ui,
                    )),
            )
            .child(labeled_field_full(
                tr("Only these chats or tasks (optional)"),
                self.allow_targets_input.clone(),
                ui,
            ))
    }

    fn render_quota_section(&self, ui: UiColors, cx: &mut Context<Self>) -> impl IntoElement {
        let keep_awake = self.form_keep_awake;
        section_card(ui)
            .child(ui::section_label(tr("Limits and country"), ui))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_end()
                    .gap_3()
                    .child(labeled_field(
                        tr("Keep 5h quota reserve (%)"),
                        self.reserve_5h_input.clone(),
                        170.,
                        ui,
                    ))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .pb_1()
                            .child(ui::switch("flow-keep-awake", keep_awake, ui).on_click(
                                cx.listener(move |this, _, _, cx| {
                                    this.form_keep_awake = !keep_awake;
                                    this.on_form_edited(cx);
                                }),
                            ))
                            .child(
                                div()
                                    .text_size(px(theme::TEXT_SM))
                                    .text_color(ui.foreground)
                                    .child(tr("Keep computer awake while running")),
                            ),
                    ),
            )
            .when(!self.form_agents.is_empty(), |card| {
                card.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            div()
                                .text_size(px(theme::TEXT_XS))
                                .text_color(ui.text_muted)
                                .child(tr("Agent priority order")),
                        )
                        .children(self.form_agents.iter().enumerate().map(|(index, cand)| {
                            let label = crate::agent_registry::descriptor(&cand.agent_id, cx)
                                .map(|d| d.name)
                                .unwrap_or_else(|| cand.agent_id.clone());
                            div()
                                .px_2()
                                .py_1()
                                .rounded(px(RADIUS_SM))
                                .border_1()
                                .border_color(ui.divider)
                                .flex()
                                .items_center()
                                .justify_between()
                                .child(
                                    div()
                                        .text_size(px(theme::TEXT_SM))
                                        .text_color(ui.foreground)
                                        .child(format!("{}. {label}", index + 1)),
                                )
                                .when(index > 0, |row| {
                                    row.child(
                                        ui::icon_button(("agent-up", index), IconName::ArrowUp, ui)
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.move_agent_up(index, cx);
                                            })),
                                    )
                                })
                        })),
                )
            })
    }

    fn render_agent_section(&self, ui: UiColors) -> impl IntoElement {
        let hint = if self.form_trigger_plugin == "flux.yandex" {
            tr(
                "Placeholders: {{trigger.key}}, {{trigger.summary}}, {{trigger.author}}, {{trigger.comment_text}}",
            )
        } else {
            tr("Placeholders: {{trigger.chat_title}}, {{trigger.sender}}, {{trigger.text}}")
        };

        section_card(ui)
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(ui::section_label(tr("Agent prompt"), ui))
                    .child(ui::badge(tr("Read-only"), ui.info)),
            )
            .child(
                div()
                    .w_full()
                    .flex()
                    .flex_col()
                    .p_2()
                    .rounded(px(RADIUS_SM))
                    .border_1()
                    .border_color(ui.input_border)
                    .bg(ui.input_background)
                    .child(self.prompt_input.clone()),
            )
            .child(
                div()
                    .text_size(px(theme::TEXT_XS))
                    .text_color(ui.text_muted)
                    .child(hint),
            )
    }

    fn render_approval_section(
        &self,
        autonomy_valid: bool,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let require_approval =
            self.form_approval_mode == ApprovalMode::RequireApproval || !autonomy_valid;
        let show_revoked_badge = require_approval && self.autonomy_revoked_notice;
        let action_label = self.form_action_label.clone();

        section_card(ui)
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(ui::section_label(tr("Approval and action"), ui))
                    .when(!action_label.is_empty(), |row| {
                        row.child(
                            div()
                                .text_size(px(theme::TEXT_XS))
                                .text_color(ui.text_muted)
                                .child(action_label),
                        )
                    }),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_2()
                    .child(
                        chip_button(
                            "mode-require-approval",
                            tr("With approval"),
                            require_approval,
                            ui,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.autonomy_revoked_notice = false;
                            if this.form_approval_mode != ApprovalMode::RequireApproval {
                                this.form_approval_mode = ApprovalMode::RequireApproval;
                                this.save_current(false, cx);
                            } else {
                                cx.notify();
                            }
                        })),
                    )
                    .child(
                        chip_button(
                            "mode-full-autonomy",
                            tr("Full autonomy"),
                            !require_approval,
                            ui,
                        )
                        .on_click(cx.listener(move |this, _, window, cx| {
                            if this.form_approval_mode != ApprovalMode::FullAutonomy
                                || !autonomy_valid
                            {
                                this.request_full_autonomy(window, cx);
                            }
                        })),
                    )
                    .when(!require_approval, |row| {
                        row.child(ui::badge(tr("Confirmed"), ui.warning))
                    })
                    .when(show_revoked_badge, |row| {
                        row.child(ui::badge(tr("Autonomy reset"), ui.warning))
                    }),
            )
            .child(
                div()
                    .text_size(px(theme::TEXT_XS))
                    .text_color(ui.text_muted)
                    .child(if require_approval {
                        tr("Drafts pause in the Pulse and remote bot until you click Send or Reject.")
                    } else {
                        tr("Replies go directly to the triggering chat or task without a confirmation card.")
                    }),
            )
    }

    fn render_pulse(&self, ui: UiColors, cx: &mut Context<Self>) -> impl IntoElement {
        let (approvals, runs, queue, digest) = self
            .model(cx)
            .map(|m| {
                let model = m.read(cx);
                let s = model.snapshot();
                (
                    s.pending_approvals.clone(),
                    model.recent_runs().to_vec(),
                    s.paused_queue.clone(),
                    s.digest.clone(),
                )
            })
            .unwrap_or_default();

        let queue_total = queue.len() + digest.len();
        let pulse_open = self.pulse_open;
        let active_tab = self.pulse_tab;

        div()
            .flex_none()
            .flex()
            .flex_col()
            .border_t_1()
            .border_color(ui.divider)
            .child(
                div()
                    .h(px(36.))
                    .px_3()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .id("toggle-pulse")
                                    .flex()
                                    .items_center()
                                    .gap_1p5()
                                    .cursor_pointer()
                                    .text_size(px(theme::TEXT_SM))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(ui.foreground)
                                    .child(
                                        icon(
                                            if pulse_open {
                                                IconName::ChevronDown
                                            } else {
                                                IconName::ChevronRight
                                            },
                                            ui.text_muted,
                                        )
                                        .size(px(13.)),
                                    )
                                    .child(tr("Pulse"))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.pulse_open = !this.pulse_open;
                                        cx.notify();
                                    })),
                            )
                            .child(self.pulse_tab_button(
                                "pulse-tab-approvals",
                                PulseTab::Approvals,
                                tr("Approvals"),
                                approvals.len(),
                                ui.warning,
                                ui,
                                cx,
                            ))
                            .child(self.pulse_tab_button(
                                "pulse-tab-runs",
                                PulseTab::Runs,
                                tr("Runs"),
                                runs.len(),
                                ui.accent,
                                ui,
                                cx,
                            ))
                            .child(self.pulse_tab_button(
                                "pulse-tab-queue",
                                PulseTab::Queue,
                                tr("Queue & Digest"),
                                queue_total,
                                ui.info,
                                ui,
                                cx,
                            )),
                    ),
            )
            .when(pulse_open, |col| {
                col.child(
                    div()
                        .id("pulse-body")
                        .h(px(196.))
                        .overflow_y_scroll()
                        .border_t_1()
                        .border_color(ui.divider)
                        .p_3()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .map(|body| match active_tab {
                            PulseTab::Approvals => {
                                self.render_approvals_tab(body, &approvals, ui, cx)
                            }
                            PulseTab::Runs => self.render_runs_tab(body, &runs, ui, cx),
                            PulseTab::Queue => {
                                self.render_queue_digest_tab(body, &queue, &digest, ui, cx)
                            }
                        }),
                )
            })
    }

    #[allow(clippy::too_many_arguments)]
    fn pulse_tab_button(
        &self,
        id: &'static str,
        tab: PulseTab,
        label: &'static str,
        count: usize,
        badge_color: gpui::Hsla,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let active = self.pulse_tab == tab && self.pulse_open;
        div()
            .id(id)
            .px_2()
            .py_1()
            .rounded(px(RADIUS_SM))
            .flex()
            .items_center()
            .gap_1p5()
            .cursor_pointer()
            .text_size(px(theme::TEXT_SM))
            .when(active, |el| {
                el.bg(ui.accent_soft)
                    .text_color(ui.accent_text)
                    .font_weight(FontWeight::MEDIUM)
            })
            .when(!active, |el| {
                el.text_color(ui.text_muted)
                    .hover(move |s| s.bg(ui.hover).text_color(ui.foreground))
            })
            .child(label)
            .when(count > 0, |el| {
                el.child(ui::badge(count.to_string(), badge_color))
            })
            .on_click(cx.listener(move |this, _, _, cx| {
                this.pulse_tab = tab;
                this.pulse_open = true;
                cx.notify();
            }))
    }

    fn render_approvals_tab(
        &self,
        container: gpui::Stateful<gpui::Div>,
        approvals: &[ApprovalSummary],
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        if approvals.is_empty() {
            return container.child(
                div()
                    .py_4()
                    .text_size(px(theme::TEXT_SM))
                    .text_color(ui.text_muted)
                    .child(tr("No drafts awaiting approval.")),
            );
        }
        container.children(approvals.iter().map(|approval| {
            let id = approval.approval_id.clone();
            let approve_id = id.clone();
            let reject_id = id.clone();
            let edit_input = self.draft_edits.get(&id).cloned();
            let original_draft = approval.draft_text.clone();
            let header = if approval.channel.is_empty() {
                approval.title.clone()
            } else {
                format!("{} · {}", approval.title, approval.channel)
            };

            div()
                .p_3()
                .rounded(px(RADIUS_MD))
                .border_1()
                .border_color(ui.island_border)
                .bg(ui.input_background)
                .flex()
                .flex_col()
                .gap_2()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .child(
                            div()
                                .text_size(px(theme::TEXT_SM))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(ui.foreground)
                                .child(header),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_1p5()
                                .when(approval.tainted, |row| {
                                    row.child(ui::badge(tr("Foreign text"), ui.warning))
                                })
                                .children(approval.target.clone().map(|t| ui::badge(t, ui.dim))),
                        ),
                )
                .child(match edit_input {
                    Some(input) => div().w_full().flex().flex_col().child(input),
                    None => div()
                        .p_2()
                        .rounded(px(RADIUS_SM))
                        .bg(ui.island)
                        .text_size(px(theme::TEXT_SM))
                        .text_color(ui.foreground)
                        .child(approval.draft_text.clone()),
                })
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_end()
                        .gap_2()
                        .child(
                            ui::text_button(
                                SharedString::from(format!("reject-appr-{id}")),
                                tr("Reject"),
                                true,
                                ui,
                            )
                            .on_click(cx.listener(
                                move |this, _, _, cx| {
                                    if let Some(model) = this.model(cx) {
                                        model.update(cx, |m, cx| {
                                            m.resolve_approval(
                                                reject_id.clone(),
                                                ApprovalResolution::Reject,
                                                cx,
                                            );
                                        });
                                    }
                                },
                            )),
                        )
                        .child(
                            ui::primary_button(
                                SharedString::from(format!("approve-appr-{id}")),
                                tr("Send"),
                                true,
                                ui,
                            )
                            .on_click(cx.listener(
                                move |this, _, _, cx| {
                                    let edited = this
                                        .draft_edits
                                        .get(&approve_id)
                                        .map(|f| f.read(cx).text());
                                    let resolution = match edited {
                                        Some(text) if text != original_draft => {
                                            ApprovalResolution::ApproveEdited { edited_text: text }
                                        }
                                        _ => ApprovalResolution::Approve,
                                    };
                                    if let Some(model) = this.model(cx) {
                                        model.update(cx, |m, cx| {
                                            m.resolve_approval(approve_id.clone(), resolution, cx);
                                        });
                                    }
                                },
                            )),
                        ),
                )
        }))
    }

    fn render_runs_tab(
        &self,
        container: gpui::Stateful<gpui::Div>,
        runs: &[RunLogEntry],
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        if runs.is_empty() {
            return container.child(
                div()
                    .py_4()
                    .text_size(px(theme::TEXT_SM))
                    .text_color(ui.text_muted)
                    .child(tr("No completed runs yet.")),
            );
        }
        container.children(runs.iter().rev().take(40).cloned().map(|entry| {
            let status_color = match entry.status {
                RunStatus::Completed => ui.success,
                RunStatus::Paused | RunStatus::WaitingApproval => ui.warning,
                RunStatus::Failed => ui.error,
                _ => ui.dim,
            };
            let duration_secs = entry.finished_at_unix.saturating_sub(entry.started_at_unix);
            let duration_text = format!("{duration_secs}s");
            let chat_target = entry.agent_id.clone().zip(entry.session_id.clone());

            div()
                .px_3()
                .py_2()
                .rounded(px(RADIUS_SM))
                .border_1()
                .border_color(ui.divider)
                .flex()
                .items_center()
                .justify_between()
                .gap_3()
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(ui::badge(run_status_label(&entry.status), status_color))
                        .child(
                            div()
                                .text_size(px(theme::TEXT_SM))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(ui.foreground)
                                .child(entry.flow_id.0.clone()),
                        )
                        .child(
                            div()
                                .flex_1()
                                .truncate()
                                .text_size(px(theme::TEXT_SM))
                                .text_color(ui.text_muted)
                                .child(entry.summary),
                        ),
                )
                .child(
                    div()
                        .flex_none()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(
                            div()
                                .text_size(px(theme::TEXT_XS))
                                .text_color(ui.dim)
                                .child(duration_text),
                        )
                        .children(chat_target.map(|(agent_id, session_id)| {
                            let run_id = entry.run_id.0.clone();
                            ui::text_button(
                                SharedString::from(format!("open-chat-{run_id}")),
                                tr("Chat ↗"),
                                false,
                                ui,
                            )
                            .on_click(cx.listener(
                                move |_, _, _, cx| {
                                    let _ =
                                        flow_service::open_session_chat(&agent_id, &session_id, cx);
                                },
                            ))
                        })),
                )
        }))
    }

    fn render_queue_digest_tab(
        &self,
        container: gpui::Stateful<gpui::Div>,
        queue: &[flux_flow::QueuedEvent],
        digest: &[flux_flow::DigestEntry],
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        if queue.is_empty() && digest.is_empty() {
            return container.child(
                div()
                    .py_4()
                    .text_size(px(theme::TEXT_SM))
                    .text_color(ui.text_muted)
                    .child(tr("Nothing is paused or waiting in the offline digest.")),
            );
        }
        container
            .when(!queue.is_empty(), |col| {
                col.child(ui::section_label(tr("Paused queue"), ui))
                    .children(queue.iter().map(|item| {
                        div()
                            .px_3()
                            .py_2()
                            .rounded(px(RADIUS_SM))
                            .border_1()
                            .border_color(ui.divider)
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        div()
                                            .text_size(px(theme::TEXT_SM))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(ui.foreground)
                                            .child(item.flow_id.0.clone()),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(theme::TEXT_SM))
                                            .text_color(ui.text_muted)
                                            .child(item.latest_event.label.clone()),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_1p5()
                                    .when(item.coalesced_count > 1, |r| {
                                        r.child(ui::badge(
                                            format!("×{}", item.coalesced_count),
                                            ui.dim,
                                        ))
                                    })
                                    .child(ui::badge(pause_reason_label(&item.reason), ui.warning)),
                            )
                    }))
            })
            .when(!digest.is_empty(), |col| {
                col.child(ui::section_label(tr("While Flux was closed"), ui))
                    .children(digest.iter().map(|entry| {
                        let id = entry.digest_id.clone();
                        let process_id = id.clone();
                        let dismiss_id = id.clone();
                        div()
                            .px_3()
                            .py_2()
                            .rounded(px(RADIUS_SM))
                            .border_1()
                            .border_color(ui.island_border)
                            .bg(ui.input_background)
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_3()
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        div()
                                            .text_size(px(theme::TEXT_SM))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(ui.foreground)
                                            .child(entry.event.label.clone()),
                                    )
                                    .child(ui::badge(digest_reason_label(&entry.reason), ui.info))
                                    .when(entry.coalesced_count > 1, |r| {
                                        r.child(ui::badge(
                                            format!("×{}", entry.coalesced_count),
                                            ui.dim,
                                        ))
                                    }),
                            )
                            .child(
                                div()
                                    .flex_none()
                                    .flex()
                                    .items_center()
                                    .gap_1p5()
                                    .child(
                                        ui::primary_button(
                                            SharedString::from(format!("process-digest-{id}")),
                                            tr("Process"),
                                            true,
                                            ui,
                                        )
                                        .on_click(
                                            cx.listener(move |this, _, _, cx| {
                                                if let Some(model) = this.model(cx) {
                                                    model.update(cx, |m, cx| {
                                                        m.process_digest(process_id.clone(), cx);
                                                    });
                                                }
                                            }),
                                        ),
                                    )
                                    .child(
                                        ui::text_button(
                                            SharedString::from(format!("dismiss-digest-{id}")),
                                            tr("Hide"),
                                            false,
                                            ui,
                                        )
                                        .on_click(
                                            cx.listener(move |this, _, _, cx| {
                                                if let Some(model) = this.model(cx) {
                                                    model.update(cx, |m, cx| {
                                                        m.dismiss_digest(dismiss_id.clone(), cx);
                                                    });
                                                }
                                            }),
                                        ),
                                    ),
                            )
                    }))
            })
    }
}

impl Render for FlowsView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ui = Theme::ui(cx);

        div()
            .id("flows-view")
            .track_focus(&self.focus_handle)
            .size_full()
            .flex()
            .flex_col()
            .font_family(theme::UI_FONT)
            .text_size(px(theme::TEXT_MD))
            .text_color(ui.foreground)
            .child(self.render_header(ui, cx))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_row()
                    .child(self.render_sidebar(ui, cx))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .min_h_0()
                            .flex()
                            .flex_col()
                            .child(self.render_editor(ui, cx))
                            .child(self.render_pulse(ui, cx)),
                    ),
            )
    }
}

// --- Pure UI helpers ---

fn section_card(ui: UiColors) -> gpui::Div {
    div()
        .p_3p5()
        .rounded(px(RADIUS_MD))
        .border_1()
        .border_color(ui.divider)
        .flex()
        .flex_col()
        .gap_2p5()
}

fn chip_button(
    id: impl Into<gpui::ElementId>,
    label: impl Into<SharedString>,
    active: bool,
    ui: UiColors,
) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .px_2p5()
        .py_1()
        .rounded(px(RADIUS_SM))
        .border_1()
        .text_size(px(theme::TEXT_SM))
        .cursor_pointer()
        .when(active, |el| {
            el.border_color(UiColors::tint(ui.accent, 0.55))
                .bg(ui.accent_soft)
                .text_color(ui.accent_text)
                .font_weight(FontWeight::MEDIUM)
        })
        .when(!active, |el| {
            el.border_color(ui.input_border)
                .bg(ui.input_background)
                .text_color(ui.text_muted)
                .hover(move |s| s.bg(ui.hover).text_color(ui.foreground))
        })
        .child(label.into())
}

fn labeled_field(
    label: &'static str,
    input: Entity<TextInput>,
    width: f32,
    ui: UiColors,
) -> impl IntoElement {
    div()
        .w(px(width))
        .flex()
        .flex_col()
        .gap_1()
        .child(
            div()
                .text_size(px(theme::TEXT_XS))
                .text_color(ui.text_muted)
                .child(label),
        )
        .child(input)
}

fn labeled_field_full(
    label: &'static str,
    input: Entity<TextInput>,
    ui: UiColors,
) -> impl IntoElement {
    div()
        .w_full()
        .flex()
        .flex_col()
        .gap_1()
        .child(
            div()
                .text_size(px(theme::TEXT_XS))
                .text_color(ui.text_muted)
                .child(label),
        )
        .child(input)
}

fn plugin_short_name(plugin_id: &str) -> &'static str {
    match plugin_id {
        "flux.fluxgram" => "FluxGram",
        "flux.yandex" => tr("Yandex Tracker"),
        _ => tr("Plugin"),
    }
}

fn trigger_label(trigger_id: &str) -> &'static str {
    match trigger_id {
        "mention" => tr("Mention"),
        "direct-message" => tr("Direct message"),
        "new-message" => tr("Any message"),
        "summoned" => tr("Summoned"),
        "assigned" => tr("Assigned to me"),
        "board-update" => tr("Board updated"),
        _ => tr("Trigger"),
    }
}

fn run_status_label(status: &RunStatus) -> &'static str {
    match status {
        RunStatus::Running => tr("Running"),
        RunStatus::WaitingApproval => tr("Waiting approval"),
        RunStatus::Paused => tr("Paused"),
        RunStatus::Completed => tr("Completed"),
        RunStatus::Skipped => tr("Skipped"),
        RunStatus::Rejected => tr("Rejected"),
        RunStatus::Cancelled => tr("Cancelled"),
        RunStatus::Failed => tr("Failed"),
    }
}

fn parse_hm(text: &str) -> Option<(u8, u8)> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return None;
    }
    let (h, m) = trimmed.split_once(':')?;
    let hour = h.trim().parse::<u8>().ok()?;
    let minute = m.trim().parse::<u8>().ok()?;
    (hour <= 23 && minute <= 59).then_some((hour, minute))
}

fn parse_quiet_hours(start: &str, end: &str) -> Option<QuietHours> {
    let (sh, sm) = parse_hm(start)?;
    let (eh, em) = parse_hm(end)?;
    Some(QuietHours {
        start_hour: sh,
        start_minute: sm,
        end_hour: eh,
        end_minute: em,
    })
}

/// Helper for scenario tests to build a live synthetic trigger event timestamped `now`.
#[cfg(feature = "scenario")]
pub(crate) fn now_unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_quiet_hours_cleanly() {
        assert_eq!(
            parse_quiet_hours("23:00", "09:30"),
            Some(QuietHours {
                start_hour: 23,
                start_minute: 0,
                end_hour: 9,
                end_minute: 30,
            })
        );
        assert_eq!(parse_quiet_hours("", "09:00"), None);
        assert_eq!(parse_quiet_hours("25:00", "09:00"), None);
    }
}
