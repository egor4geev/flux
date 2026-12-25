use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;

use flux_flow::{AgentSelection, ApprovalMode, Flow, FlowScope, SandboxProfile};
use gpui::prelude::*;
use gpui::{
    App, Bounds, Context, Entity, FocusHandle, Focusable, ScrollHandle, Size, Subscription, Window,
};

use crate::service::{self, FlowsModel};
use crate::ui::editor::{
    ConditionCombinator, FlowsView, InspectorTab, LeftTab, PanelGlide, PausePolicyChoice, PulseTab,
};
use crate::view::ai_builder::AiBuilderMode;
use crate::view::geometry::CanvasCamera;
use flux_agents::LatestLimits;
use flux_base::i18n::tr;
use flux_base::input::{InputEvent, TextInput};
use flux_base::prompt_input::{PromptInput, PromptInputEvent};

impl Focusable for FlowsView {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl FlowsView {
    pub fn new(project_root: Option<PathBuf>, cx: &mut Context<Self>) -> Self {
        let name_input = cx.new(|cx| TextInput::new(tr("Flow name"), cx));
        let node_title_input = cx.new(|cx| TextInput::new(tr("Block title"), cx));
        let zone_title_input = cx.new(|cx| TextInput::new(tr("Group title"), cx).compact());
        let blocks_search_input = cx.new(|cx| TextInput::new(tr("Search blocks…"), cx));
        let picker_search_input = cx.new(|cx| TextInput::new(tr("Search blocks…"), cx));
        let target_search_input = cx.new(|cx| TextInput::new(tr("Search chats…"), cx));
        let ai_builder_input = cx.new(|cx| {
            PromptInput::new(tr("Describe what this automation should do…"), cx).max_rows(8)
        });
        let prompt_input = cx.new(|cx| PromptInput::new(tr("Instructions for the agent…"), cx));
        let cooldown_input = cx.new(|cx| TextInput::new("60", cx));
        let streak_input = cx.new(|cx| TextInput::new("3", cx));
        let allow_targets_input =
            cx.new(|cx| TextInput::new(tr("All allowed (comma-separated)"), cx));
        let deny_targets_input = cx.new(|cx| TextInput::new(tr("None (comma-separated)"), cx));
        let quiet_start_input = cx.new(|cx| TextInput::new("23:00", cx));
        let quiet_end_input = cx.new(|cx| TextInput::new("09:00", cx));
        let reserve_5h_input = cx.new(|cx| TextInput::new("25", cx));
        let dry_run_input = cx.new(|cx| TextInput::new(tr("Sample message (optional)"), cx));
        let trigger_stale_mins_input = cx.new(|cx| TextInput::new("30", cx));
        let trigger_coalesce_input = cx.new(|cx| TextInput::new("chat", cx));
        let trigger_settings_json_input = cx.new(|cx| TextInput::new("{}", cx));
        let timer_interval_input = cx.new(|cx| TextInput::new("60", cx));
        let timer_cron_input = cx.new(|cx| TextInput::new("0 9 * * 1-5", cx));
        let agent_protected_branches_input = cx.new(|cx| TextInput::new("main, master", cx));
        let agent_max_turns_input = cx.new(|cx| TextInput::new("6", cx));
        let agent_timeout_input = cx.new(|cx| TextInput::new("180", cx));
        let branch_add_input = cx.new(|cx| TextInput::new(tr("New branch name…"), cx));
        let group_name_input = cx.new(|cx| TextInput::new(tr("New group name…"), cx));
        let group_project_path_input = cx.new(|cx| TextInput::new(tr("/path/to/repo"), cx));
        let group_rule_field_input = cx.new(|cx| TextInput::new("queue", cx));
        let group_rule_equals_input = cx.new(|cx| TextInput::new("BACKEND", cx));
        let approval_title_input = cx.new(|cx| TextInput::new(tr("Card title"), cx));
        let approval_channel_input = cx.new(|cx| TextInput::new("{{trigger.chat_title}}", cx));
        let approval_target_input = cx.new(|cx| TextInput::new("{{trigger.chat}}", cx));
        let approval_body_input = cx.new(|cx| TextInput::new("{{last.text}}", cx));
        let action_raw_json_input = cx.new(|cx| TextInput::new("{}", cx));
        let fluxop_primary_input = cx.new(|cx| TextInput::new("", cx));
        let fluxop_secondary_input = cx.new(|cx| TextInput::new("", cx));

        let mut subs = Vec::new();
        for input in [
            &name_input,
            &node_title_input,
            &cooldown_input,
            &streak_input,
            &allow_targets_input,
            &deny_targets_input,
            &quiet_start_input,
            &quiet_end_input,
            &reserve_5h_input,
            &trigger_stale_mins_input,
            &trigger_coalesce_input,
            &trigger_settings_json_input,
            &timer_interval_input,
            &timer_cron_input,
            &agent_protected_branches_input,
            &agent_max_turns_input,
            &agent_timeout_input,
            &approval_title_input,
            &approval_channel_input,
            &approval_target_input,
            &approval_body_input,
            &action_raw_json_input,
            &fluxop_primary_input,
            &fluxop_secondary_input,
        ] {
            subs.push(cx.subscribe(input, |this, _, _: &InputEvent, cx| {
                this.on_form_edited(cx);
            }));
        }
        subs.extend(watch_fields(
            [
                &blocks_search_input,
                &picker_search_input,
                &target_search_input,
            ],
            [&prompt_input, &ai_builder_input],
            cx,
        ));
        subs.extend(watch_app(cx));

        let mut view = Self {
            focus_handle: cx.focus_handle(),
            project_root,
            selected_flow: None,
            loaded_flow: None,
            selected_node: None,
            multi_selection: Vec::new(),
            selected_zone: None,
            renaming_zone: None,
            zone_title_input,
            zone_rename_focus_out: None,
            new_zone_point: None,
            loading_form: false,
            dirty: false,
            autonomy_revoked_notice: false,
            undo_histories: HashMap::new(),
            list_menu: None,
            rename_dialog: None,
            canvas_notice: None,
            camera: CanvasCamera::default(),
            needs_fit: true,
            auto_fit: true,
            fit_beside_right: false,
            seen_canvas: Size::default(),
            seen_right: 0.,
            right_settling: 0,
            reveal: None,
            interaction: None,
            hovered_edge: None,
            hovered_wire_actions_rect: Rc::new(RefCell::new(None)),
            viewport_bounds: Rc::new(Cell::new(Bounds::default())),
            root_bounds: Rc::new(Cell::new(Bounds::default())),
            measured_heights: Rc::new(RefCell::new(HashMap::new())),
            wire_hit_cache: Rc::new(RefCell::new(Vec::new())),
            node_hit_rects: Rc::new(RefCell::new(Vec::new())),
            node_world_rects: Rc::new(RefCell::new(Vec::new())),
            pulse_phase: 0.0,
            pulse_ticker: None,
            left_menu_open: true,
            left_tab: LeftTab::Flows,
            inspector_open: false,
            inspector_tab: InspectorTab::Settings,
            leaving_inspector_node: None,
            pulse_open: false,
            pulse_tab: PulseTab::Approvals,
            pulse_height: None,
            pulse_resizing: false,
            open_run: None,
            issues_open: false,
            required_fields: RefCell::default(),
            left_segments: Rc::default(),
            inspector_segments: Rc::default(),
            builder_segments: Rc::default(),
            pulse_segments: Rc::default(),
            left_glide: PanelGlide::new(true),
            pulse_glide: PanelGlide::new(false),
            right_glide: PanelGlide::new(false),
            right_is_builder: false,
            highlighted_run: None,
            picker_open: false,
            picker_insert_edge: None,
            picker_selected: 0,
            picker_scroll_handle: ScrollHandle::new(),
            picker_needs_scroll: Cell::new(false),
            target_picker: None,
            target_search_input,
            targets_cache: RefCell::new(None),
            picker_search_input,
            ai_builder_open: false,
            ai_builder_mode: AiBuilderMode::CreateNew,
            ai_builder_input,
            ai_builder_error: None,
            builder_agent: None,
            builder_chats: HashMap::new(),
            builder_new: None,
            step_chat: None,
            builder_show_new: false,
            needs_canvas_focus: false,
            catalog_cache: RefCell::new(None),
            name_input,
            form_scope: FlowScope::Global,
            node_title_input,
            blocks_search_input,
            dry_run_input,
            form_trigger_plugin: String::new(),
            form_trigger_id: String::new(),
            form_filter_self: true,
            form_pause_policy: PausePolicyChoice::QueueAndRun,
            trigger_stale_mins_input,
            trigger_coalesce_input,
            trigger_params: Vec::new(),
            trigger_last_focused_param: None,
            trigger_settings_json_input,
            form_private_picks: Vec::new(),
            timer_interval_input,
            timer_cron_input,
            cooldown_input,
            streak_input,
            allow_targets_input,
            deny_targets_input,
            quiet_start_input,
            quiet_end_input,
            cond_mode: ConditionCombinator::None,
            cond_rules: Vec::new(),
            reserve_5h_input,
            form_reserve_5h_initial: String::from("25"),
            form_keep_awake: false,
            form_agents: Vec::new(),
            prompt_input,
            form_agent_selection: AgentSelection::FromRouter,
            form_model: None,
            form_effort: None,
            agent_choices: RefCell::default(),
            form_sandbox: SandboxProfile::ReadOnly,
            form_allow_git_push: false,
            agent_protected_branches_input,
            agent_max_turns_input,
            agent_timeout_input,
            form_reuse_session: true,
            form_branches: Vec::new(),
            form_default_port: String::from("done"),
            branch_add_input,
            group_name_input,
            group_project_path_input,
            group_rule_field_input,
            group_rule_equals_input,
            group_rule_target_project: None,
            form_approval_mode: ApprovalMode::RequireApproval,
            approval_title_input,
            approval_channel_input,
            approval_target_input,
            approval_body_input,
            form_allow_edit: true,
            action_params: Vec::new(),
            action_last_focused_param: None,
            action_raw_json_mode: false,
            action_raw_json_input,
            form_action_templates: None,
            fluxop_primary_input,
            fluxop_secondary_input,
            fluxop_bool_flag: false,
            draft_edits: HashMap::new(),
            draft_initial_texts: HashMap::new(),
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

    pub(in crate::ui) fn is_any_text_input_focused(&self, window: &Window, cx: &App) -> bool {
        if self.builder_has_focus(window, cx) {
            return true;
        }
        let fixed_focused = [
            &self.name_input,
            &self.node_title_input,
            &self.zone_title_input,
            &self.blocks_search_input,
            &self.picker_search_input,
            &self.target_search_input,
            &self.dry_run_input,
            &self.cooldown_input,
            &self.streak_input,
            &self.allow_targets_input,
            &self.deny_targets_input,
            &self.quiet_start_input,
            &self.quiet_end_input,
            &self.reserve_5h_input,
            &self.trigger_stale_mins_input,
            &self.trigger_coalesce_input,
            &self.trigger_settings_json_input,
            &self.timer_interval_input,
            &self.timer_cron_input,
            &self.agent_protected_branches_input,
            &self.agent_max_turns_input,
            &self.agent_timeout_input,
            &self.branch_add_input,
            &self.group_name_input,
            &self.group_project_path_input,
            &self.group_rule_field_input,
            &self.group_rule_equals_input,
            &self.approval_title_input,
            &self.approval_channel_input,
            &self.approval_target_input,
            &self.approval_body_input,
            &self.action_raw_json_input,
            &self.fluxop_primary_input,
            &self.fluxop_secondary_input,
        ]
        .iter()
        .any(|inp| inp.focus_handle(cx).is_focused(window));
        if fixed_focused
            || self.prompt_input.focus_handle(cx).is_focused(window)
            || self.ai_builder_input.focus_handle(cx).is_focused(window)
        {
            return true;
        }
        if self.cond_rules.iter().any(|r| {
            r.field_input.focus_handle(cx).is_focused(window)
                || r.value_input.focus_handle(cx).is_focused(window)
        }) {
            return true;
        }
        if self
            .action_params
            .iter()
            .chain(self.trigger_params.iter())
            .any(|p| p.input.focus_handle(cx).is_focused(window))
        {
            return true;
        }
        self.draft_edits
            .values()
            .any(|d| d.focus_handle(cx).is_focused(window))
    }

    // --- State synchronization, Undo/Redo, and Graph Editing Actions ---

    pub(in crate::ui) fn model(&self, cx: &App) -> Option<Entity<FlowsModel>> {
        service::global(cx)
    }

    pub(in crate::ui) fn current_flow(&self, cx: &App) -> Option<Flow> {
        let selected = self.selected_flow.as_ref()?;
        self.model(cx)?
            .read(cx)
            .snapshot()
            .flows
            .iter()
            .find(|f| &f.id == selected)
            .cloned()
    }
}

/// The searches of the lists and the fields of several lines.
fn watch_fields(
    [blocks, picker, targets]: [&Entity<TextInput>; 3],
    [prompt, builder]: [&Entity<PromptInput>; 2],
    cx: &mut Context<FlowsView>,
) -> [Subscription; 5] {
    [
        cx.subscribe(blocks, |_, _, _: &InputEvent, cx| cx.notify()),
        cx.subscribe(picker, |this, _, _: &InputEvent, cx| {
            this.picker_selected = 0;
            cx.notify();
        }),
        cx.subscribe(targets, |this, _, _: &InputEvent, cx| {
            if let Some(picker) = &mut this.target_picker {
                picker.selected = 0;
                picker.needs_scroll.set(true);
            }
            cx.notify();
        }),
        cx.subscribe(prompt, |this, _, event: &PromptInputEvent, cx| {
            if matches!(event, PromptInputEvent::Changed) {
                this.on_form_edited(cx);
            }
        }),
        cx.subscribe(builder, |_, _, event: &PromptInputEvent, cx| {
            if matches!(event, PromptInputEvent::Changed) {
                cx.notify();
            }
        }),
    ]
}

/// What the window shows besides the flows' own: the limits, the country, the engine's state.
fn watch_app(cx: &mut Context<FlowsView>) -> Vec<Subscription> {
    let mut subs = vec![cx.observe_global::<LatestLimits>(|_, cx| cx.notify())];
    if let Some(region) = flux_base::region_guard::global(cx) {
        subs.push(cx.observe(&region, |_, _, cx| cx.notify()));
    }
    if let Some(model) = service::global(cx) {
        subs.push(cx.observe(&model, |this, _, cx| {
            this.sync_from_model(cx);
            cx.notify();
        }));
    }
    subs
}
