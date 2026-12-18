use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;

use flux_flow::{
    AgentCandidate, AgentSelection, ApprovalMode, EdgeId, FlowId, FlowScope, NodeId, RunId,
    SandboxProfile,
};
use flux_plugin::automation::AutomationTarget;
use gpui::{Bounds, Entity, FocusHandle, Pixels, ScrollHandle, Subscription, Task};

use crate::base::input::TextInput;
use crate::base::prompt_input::PromptInput;
use crate::flows::ui::editor::{
    CanvasInteraction, CanvasNotice, CatalogCacheEntry, ConditionCombinator, ConditionRuleEditor,
    InspectorTab, LeftTab, PanelGlide, ParamEditorField, PausePolicyChoice, PulseRightView,
    PulseTab, UndoHistory,
};
use crate::flows::view::ai_builder::AiBuilderMode;
use crate::flows::view::builder_chat::{self, BuilderChat};
use crate::flows::view::geometry::{CanvasCamera, Pt, Rect, WireCubic};
use crate::flows::view::{inspector, list_menu, targets};

/// The plugins' targets by plugin id (plugin API 0.9).
type TargetsByPlugin = HashMap<String, Vec<AutomationTarget>>;

/// Per-window Automations UI observing the app-wide [`FlowsModel`].
///
/// [`FlowsModel`]: crate::flows::service::FlowsModel
pub struct FlowsView {
    pub(in crate::flows::ui) focus_handle: FocusHandle,
    pub(in crate::flows::ui) project_root: Option<PathBuf>,
    pub(in crate::flows::ui) selected_flow: Option<FlowId>,
    pub(in crate::flows::ui::editor) loaded_flow: Option<FlowId>,
    pub(in crate::flows::ui) selected_node: Option<NodeId>,
    /// Several selected blocks (two or more; `selected_node` is then `None`), `groups.rs`.
    pub(in crate::flows::ui) multi_selection: Vec<NodeId>,
    /// The selected group (`Flow.zones`), its title in edit, and where «New group» goes.
    pub(in crate::flows::ui) selected_zone: Option<String>,
    pub(in crate::flows::ui) renaming_zone: Option<String>,
    pub(in crate::flows::ui) zone_title_input: Entity<TextInput>,
    pub(in crate::flows::ui) zone_rename_focus_out: Option<Subscription>,
    pub(in crate::flows::ui) new_zone_point: Option<Pt>,
    pub(in crate::flows::ui) loading_form: bool,
    pub(in crate::flows::ui) dirty: bool,
    pub(in crate::flows::ui) autonomy_revoked_notice: bool,
    // Undo / Redo per flow + transient canvas feedback banner.
    pub(in crate::flows::ui) undo_histories: HashMap<FlowId, UndoHistory>,
    /// The menu of the right button over a row of «My automations».
    pub(in crate::flows::ui) list_menu: Option<list_menu::ListMenu>,
    pub(in crate::flows::ui::editor) canvas_notice: Option<CanvasNotice>,
    // Canvas camera, single-gesture interaction, and hit caches.
    pub(in crate::flows::ui) camera: CanvasCamera,
    pub(in crate::flows::ui::editor) needs_fit: bool,
    pub(in crate::flows::ui) interaction: Option<CanvasInteraction>,
    pub(in crate::flows::ui) hovered_edge: Option<EdgeId>,
    pub(in crate::flows::ui) hovered_wire_actions_rect: Rc<RefCell<Option<(EdgeId, Rect)>>>,
    pub(in crate::flows::ui) viewport_bounds: Rc<Cell<Bounds<Pixels>>>,
    pub(in crate::flows::ui) measured_heights: Rc<RefCell<HashMap<NodeId, f32>>>,
    pub(in crate::flows::ui) wire_hit_cache: Rc<RefCell<Vec<(EdgeId, WireCubic)>>>,
    pub(in crate::flows::ui) node_hit_rects: Rc<RefCell<Vec<Rect>>>,
    pub(in crate::flows::ui) node_world_rects: Rc<RefCell<Vec<(NodeId, Rect)>>>,
    pub(in crate::flows::ui) pulse_phase: f32,
    pub(in crate::flows::ui::editor) pulse_ticker: Option<Task<()>>,
    // Overlay states, Block Picker modal, and smooth open/collapse glides.
    pub(in crate::flows::ui) left_menu_open: bool,
    pub(in crate::flows::ui) left_tab: LeftTab,
    pub(in crate::flows::ui) inspector_open: bool,
    pub(in crate::flows::ui) inspector_tab: InspectorTab,
    pub(in crate::flows::ui) leaving_inspector_node: Option<NodeId>,
    pub(in crate::flows::ui) pulse_open: bool,
    pub(in crate::flows::ui) pulse_tab: PulseTab,
    pub(in crate::flows::ui) pulse_right_view: PulseRightView,
    pub(in crate::flows::ui::editor) left_glide: PanelGlide,
    pub(in crate::flows::ui::editor) pulse_glide: PanelGlide,
    pub(in crate::flows::ui::editor) inspector_glide: PanelGlide,
    pub(in crate::flows::ui) highlighted_run: Option<RunId>,
    pub(in crate::flows::ui) picker_open: bool,
    pub(in crate::flows::ui) picker_insert_edge: Option<EdgeId>,
    pub(in crate::flows::ui) picker_selected: usize,
    pub(in crate::flows::ui) picker_scroll_handle: ScrollHandle,
    pub(in crate::flows::ui) picker_needs_scroll: Cell<bool>,
    /// The open «Choose a chat…» list (plugin API 0.9).
    pub(in crate::flows::ui) target_picker: Option<targets::TargetPicker>,
    pub(in crate::flows::ui) target_search_input: Entity<TextInput>,
    /// The plugins' targets the canvas chips name, by `FlowsModel::targets_gen`.
    pub(in crate::flows::ui) targets_cache: RefCell<Option<(u64, TargetsByPlugin)>>,
    pub(in crate::flows::ui) picker_search_input: Entity<TextInput>,
    // Workflow builder chat panel ("Build with Claude / Gemini", `builder_chat`)
    pub(in crate::flows::ui) ai_builder_open: bool,
    /// Before a chat's first message: edit the open workflow or make a new one.
    pub(in crate::flows::ui) ai_builder_mode: AiBuilderMode,
    /// The first message, in the panel's empty state.
    pub(in crate::flows::ui) ai_builder_input: Entity<TextInput>,
    pub(in crate::flows::ui) ai_builder_error: Option<String>,
    /// One builder chat per workflow while Flux runs.
    pub(in crate::flows::ui) builder_chats: HashMap<FlowId, BuilderChat>,
    /// The chat of a new workflow before its first version created it.
    pub(in crate::flows::ui) builder_new: Option<BuilderChat>,
    /// An agent step's chat in the builder's panel («Chat ↗»).
    pub(in crate::flows::ui) step_chat: Option<builder_chat::StepChat>,
    /// The panel shows `builder_new` (until the user selects a workflow).
    pub(in crate::flows::ui) builder_show_new: bool,
    pub(in crate::flows::ui::editor) builder_glide: PanelGlide,
    pub(in crate::flows::ui::editor) needs_canvas_focus: bool,
    pub(in crate::flows::ui::editor) catalog_cache: RefCell<Option<CatalogCacheEntry>>,
    // Shared & per-node Inspector inputs (bound strictly to `selected_node` / Flow Settings).
    pub(in crate::flows::ui) name_input: Entity<TextInput>,
    pub(in crate::flows::ui) form_scope: FlowScope,
    pub(in crate::flows::ui) node_title_input: Entity<TextInput>,
    pub(in crate::flows::ui) blocks_search_input: Entity<TextInput>,
    pub(in crate::flows::ui) dry_run_input: Entity<TextInput>,
    // Trigger inspector fields
    pub(in crate::flows::ui) form_trigger_plugin: String,
    pub(in crate::flows::ui) form_trigger_id: String,
    pub(in crate::flows::ui) form_filter_self: bool,
    pub(in crate::flows::ui) form_pause_policy: PausePolicyChoice,
    pub(in crate::flows::ui) trigger_stale_mins_input: Entity<TextInput>,
    pub(in crate::flows::ui) trigger_coalesce_input: Entity<TextInput>,
    pub(in crate::flows::ui) trigger_params: Vec<ParamEditorField>,
    pub(in crate::flows::ui) trigger_last_focused_param: Option<usize>,
    pub(in crate::flows::ui) trigger_settings_json_input: Entity<TextInput>,
    /// Private targets (hidden chats) picked in the open form: they join the flow's
    /// `private_targets` while bound.
    pub(in crate::flows::ui) form_private_picks: Vec<String>,
    pub(in crate::flows::ui) timer_interval_input: Entity<TextInput>,
    pub(in crate::flows::ui) timer_cron_input: Entity<TextInput>,
    // Guard & Condition inspector fields
    pub(in crate::flows::ui) cooldown_input: Entity<TextInput>,
    pub(in crate::flows::ui) streak_input: Entity<TextInput>,
    pub(in crate::flows::ui) allow_targets_input: Entity<TextInput>,
    pub(in crate::flows::ui) deny_targets_input: Entity<TextInput>,
    pub(in crate::flows::ui) quiet_start_input: Entity<TextInput>,
    pub(in crate::flows::ui) quiet_end_input: Entity<TextInput>,
    pub(in crate::flows::ui) cond_mode: ConditionCombinator,
    pub(in crate::flows::ui) cond_rules: Vec<ConditionRuleEditor>,
    // QuotaRouter inspector fields
    pub(in crate::flows::ui) reserve_5h_input: Entity<TextInput>,
    pub(in crate::flows::ui::editor) form_reserve_5h_initial: String,
    pub(in crate::flows::ui) form_keep_awake: bool,
    pub(in crate::flows::ui) form_agents: Vec<AgentCandidate>,
    // Agent & Fast AI Router inspector fields
    pub(in crate::flows::ui) prompt_input: Entity<PromptInput>,
    pub(in crate::flows::ui) form_agent_selection: AgentSelection,
    /// The block's own model and effort; `None` — as in the agent's settings.
    pub(in crate::flows::ui) form_model: Option<String>,
    pub(in crate::flows::ui) form_effort: Option<String>,
    /// What each agent offers for a block (its last check), read once per inspector opening.
    pub(in crate::flows::ui) agent_choices: RefCell<HashMap<String, inspector::AgentChoices>>,
    pub(in crate::flows::ui) form_sandbox: SandboxProfile,
    pub(in crate::flows::ui) form_allow_git_push: bool,
    pub(in crate::flows::ui) agent_protected_branches_input: Entity<TextInput>,
    pub(in crate::flows::ui) agent_max_turns_input: Entity<TextInput>,
    pub(in crate::flows::ui) agent_timeout_input: Entity<TextInput>,
    pub(in crate::flows::ui) form_reuse_session: bool,
    pub(in crate::flows::ui) form_branches: Vec<String>,
    pub(in crate::flows::ui) form_default_port: String,
    pub(in crate::flows::ui) branch_add_input: Entity<TextInput>,
    // Project Groups editor inputs (Flow Settings)
    pub(in crate::flows::ui) group_name_input: Entity<TextInput>,
    pub(in crate::flows::ui) group_project_path_input: Entity<TextInput>,
    pub(in crate::flows::ui) group_rule_field_input: Entity<TextInput>,
    pub(in crate::flows::ui) group_rule_equals_input: Entity<TextInput>,
    pub(in crate::flows::ui) group_rule_target_project: Option<String>,
    // Approval inspector fields
    pub(in crate::flows::ui) form_approval_mode: ApprovalMode,
    pub(in crate::flows::ui) approval_title_input: Entity<TextInput>,
    pub(in crate::flows::ui) approval_channel_input: Entity<TextInput>,
    pub(in crate::flows::ui) approval_target_input: Entity<TextInput>,
    pub(in crate::flows::ui) approval_body_input: Entity<TextInput>,
    pub(in crate::flows::ui) form_allow_edit: bool,
    // PluginAction inspector fields (schema-driven + raw JSON fallback)
    pub(in crate::flows::ui) action_params: Vec<ParamEditorField>,
    pub(in crate::flows::ui) action_last_focused_param: Option<usize>,
    pub(in crate::flows::ui) action_raw_json_mode: bool,
    pub(in crate::flows::ui) action_raw_json_input: Entity<TextInput>,
    /// The approval card's target and channel set by the target picker (`None` — as saved).
    pub(in crate::flows::ui) form_action_templates: Option<(Option<String>, Option<String>)>,
    // FluxOp inspector fields (Notify / ProjectCheck / GitWorktree)
    pub(in crate::flows::ui) fluxop_primary_input: Entity<TextInput>,
    pub(in crate::flows::ui) fluxop_secondary_input: Entity<TextInput>,
    pub(in crate::flows::ui) fluxop_bool_flag: bool,
    // Inline draft editors per pending approval id + their normalized initial text.
    pub(in crate::flows::ui) draft_edits: HashMap<String, Entity<TextInput>>,
    pub(in crate::flows::ui::editor) draft_initial_texts: HashMap<String, String>,
    pub(in crate::flows::ui::editor) _subs: Vec<Subscription>,
}
