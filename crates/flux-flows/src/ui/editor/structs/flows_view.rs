use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;

use flux_flow::{
    AgentCandidate, AgentSelection, ApprovalMode, EdgeId, FlowId, FlowScope, NodeId, RunId,
    SandboxProfile,
};
use flux_plugin::automation::AutomationTarget;
use gpui::{Bounds, Entity, FocusHandle, Pixels, ScrollHandle, Size, Subscription, Task};

use crate::ui::editor::{
    CanvasInteraction, CanvasNotice, CatalogCacheEntry, ConditionCombinator, ConditionRuleEditor,
    InspectorTab, LeftTab, PanelGlide, ParamEditorField, PausePolicyChoice, PulseTab, UndoHistory,
};
use crate::view::ai_builder::AiBuilderMode;
use crate::view::builder_chat::{self, BuilderChat};
use crate::view::geometry::{CanvasCamera, Pt, Rect, WireCubic};
use crate::view::{inspector, list_menu, targets};
use flux_base::components::Segments;
use flux_base::input::TextInput;
use flux_base::input_dialog::InputDialog;
use flux_base::prompt_input::PromptInput;

/// The plugins' targets by plugin id (plugin API 0.9).
type TargetsByPlugin = HashMap<String, Vec<AutomationTarget>>;

/// The names of the fields a plugin's tool can't do without, by the plugin and the tool.
type RequiredFields = HashMap<(String, String), Vec<String>>;

/// Per-window Automations UI observing the app-wide [`FlowsModel`].
///
/// [`FlowsModel`]: crate::service::FlowsModel
pub struct FlowsView {
    pub(in crate::ui) focus_handle: FocusHandle,
    pub(in crate::ui) project_root: Option<PathBuf>,
    pub(in crate::ui) selected_flow: Option<FlowId>,
    pub(in crate::ui::editor) loaded_flow: Option<FlowId>,
    pub(in crate::ui) selected_node: Option<NodeId>,
    /// Several selected blocks (two or more; `selected_node` is then `None`), `groups.rs`.
    pub(in crate::ui) multi_selection: Vec<NodeId>,
    /// The selected group (`Flow.zones`), its title in edit, and where «New group» goes.
    pub(in crate::ui) selected_zone: Option<String>,
    pub(in crate::ui) renaming_zone: Option<String>,
    pub(in crate::ui) zone_title_input: Entity<TextInput>,
    pub(in crate::ui) zone_rename_focus_out: Option<Subscription>,
    pub(in crate::ui) new_zone_point: Option<Pt>,
    pub(in crate::ui) loading_form: bool,
    pub(in crate::ui) dirty: bool,
    pub(in crate::ui) autonomy_revoked_notice: bool,
    // Undo / Redo per flow + transient canvas feedback banner.
    pub(in crate::ui) undo_histories: HashMap<FlowId, UndoHistory>,
    /// The menu of the right button over a row of «My automations».
    pub(in crate::ui) list_menu: Option<list_menu::ListMenu>,
    /// The question for a flow's new name, while it is open.
    pub(in crate::ui) rename_dialog: Option<(Entity<InputDialog>, Subscription)>,
    pub(in crate::ui::editor) canvas_notice: Option<CanvasNotice>,
    // Canvas camera, single-gesture interaction, and hit caches.
    pub(in crate::ui) camera: CanvasCamera,
    pub(in crate::ui::editor) needs_fit: bool,
    /// The whole flow is in sight since it was last fitted: it stays so when the canvas changes
    /// its size, until the user moves or zooms it.
    pub(in crate::ui) auto_fit: bool,
    /// The canvas was fitted or moved for the open right island: the flow takes the room back as
    /// that closes.
    pub(in crate::ui::editor) fit_beside_right: bool,
    /// The canvas' size and the right island's openness at the last frame.
    pub(in crate::ui::editor) seen_canvas: Size<Pixels>,
    pub(in crate::ui::editor) seen_right: f32,
    /// The frames left for the canvas to settle after the right island moved.
    pub(in crate::ui::editor) right_settling: u8,
    /// The block to bring into sight once the canvas has its final size.
    pub(in crate::ui::editor) reveal: Option<NodeId>,
    pub(in crate::ui) interaction: Option<CanvasInteraction>,
    pub(in crate::ui) hovered_edge: Option<EdgeId>,
    pub(in crate::ui) hovered_wire_actions_rect: Rc<RefCell<Option<(EdgeId, Rect)>>>,
    pub(in crate::ui) viewport_bounds: Rc<Cell<Bounds<Pixels>>>,
    /// The whole window's area, all the islands in it.
    pub(in crate::ui) root_bounds: Rc<Cell<Bounds<Pixels>>>,
    pub(in crate::ui) measured_heights: Rc<RefCell<HashMap<NodeId, f32>>>,
    pub(in crate::ui) wire_hit_cache: Rc<RefCell<Vec<(EdgeId, WireCubic)>>>,
    pub(in crate::ui) node_hit_rects: Rc<RefCell<Vec<Rect>>>,
    pub(in crate::ui) node_world_rects: Rc<RefCell<Vec<(NodeId, Rect)>>>,
    pub(in crate::ui) pulse_phase: f32,
    pub(in crate::ui::editor) pulse_ticker: Option<Task<()>>,
    // Overlay states, Block Picker modal, and smooth open/collapse glides.
    pub(in crate::ui) left_menu_open: bool,
    pub(in crate::ui) left_tab: LeftTab,
    pub(in crate::ui) inspector_open: bool,
    pub(in crate::ui) inspector_tab: InspectorTab,
    pub(in crate::ui) leaving_inspector_node: Option<NodeId>,
    pub(in crate::ui) pulse_open: bool,
    pub(in crate::ui) pulse_tab: PulseTab,
    /// The height the Pulse was dragged to.
    pub(in crate::ui) pulse_height: Option<f32>,
    pub(in crate::ui) pulse_resizing: bool,
    /// The run open in the Pulse, its steps under it.
    pub(in crate::ui) open_run: Option<RunId>,
    /// The list of what to fix in the flow, under the header.
    pub(in crate::ui) issues_open: bool,
    /// The required fields of the plugins' tools, by the generation of the plugins they are of.
    pub(in crate::ui::editor) required_fields: RefCell<(u64, RequiredFields)>,
    pub(in crate::ui) left_segments: Rc<Segments>,
    pub(in crate::ui) inspector_segments: Rc<Segments>,
    pub(in crate::ui) builder_segments: Rc<Segments>,
    pub(in crate::ui) pulse_segments: Rc<Segments>,
    pub(in crate::ui::editor) left_glide: PanelGlide,
    pub(in crate::ui::editor) pulse_glide: PanelGlide,
    pub(in crate::ui::editor) right_glide: PanelGlide,
    /// The right island last held the builder's chat: what it shows while it slides out.
    pub(in crate::ui) right_is_builder: bool,
    pub(in crate::ui) highlighted_run: Option<RunId>,
    pub(in crate::ui) picker_open: bool,
    pub(in crate::ui) picker_insert_edge: Option<EdgeId>,
    pub(in crate::ui) picker_selected: usize,
    pub(in crate::ui) picker_scroll_handle: ScrollHandle,
    pub(in crate::ui) picker_needs_scroll: Cell<bool>,
    /// The open «Choose a chat…» list (plugin API 0.9).
    pub(in crate::ui) target_picker: Option<targets::TargetPicker>,
    pub(in crate::ui) target_search_input: Entity<TextInput>,
    /// The plugins' targets the canvas chips name, by `FlowsModel::targets_gen`.
    pub(in crate::ui) targets_cache: RefCell<Option<(u64, TargetsByPlugin)>>,
    pub(in crate::ui) picker_search_input: Entity<TextInput>,
    // Workflow builder chat panel ("Build with Claude / Gemini", `builder_chat`)
    pub(in crate::ui) ai_builder_open: bool,
    /// Before a chat's first message: edit the open workflow or make a new one.
    pub(in crate::ui) ai_builder_mode: AiBuilderMode,
    /// The first message, in the panel's empty state.
    pub(in crate::ui) ai_builder_input: Entity<PromptInput>,
    pub(in crate::ui) ai_builder_error: Option<String>,
    /// The agent chosen for the next chat; `None` — the default one.
    pub(in crate::ui) builder_agent: Option<String>,
    /// One builder chat per workflow while Flux runs.
    pub(in crate::ui) builder_chats: HashMap<FlowId, BuilderChat>,
    /// The chat of a new workflow before its first version created it.
    pub(in crate::ui) builder_new: Option<BuilderChat>,
    /// An agent step's chat in the builder's panel («Chat ↗»).
    pub(in crate::ui) step_chat: Option<builder_chat::StepChat>,
    /// The panel shows `builder_new` (until the user selects a workflow).
    pub(in crate::ui) builder_show_new: bool,
    pub(in crate::ui::editor) needs_canvas_focus: bool,
    pub(in crate::ui::editor) catalog_cache: RefCell<Option<CatalogCacheEntry>>,
    // Shared & per-node Inspector inputs (bound strictly to `selected_node` / Flow Settings).
    pub(in crate::ui) name_input: Entity<TextInput>,
    pub(in crate::ui) form_scope: FlowScope,
    pub(in crate::ui) node_title_input: Entity<TextInput>,
    pub(in crate::ui) blocks_search_input: Entity<TextInput>,
    pub(in crate::ui) dry_run_input: Entity<TextInput>,
    // Trigger inspector fields
    pub(in crate::ui) form_trigger_plugin: String,
    pub(in crate::ui) form_trigger_id: String,
    pub(in crate::ui) form_filter_self: bool,
    pub(in crate::ui) form_pause_policy: PausePolicyChoice,
    pub(in crate::ui) trigger_stale_mins_input: Entity<TextInput>,
    pub(in crate::ui) trigger_coalesce_input: Entity<TextInput>,
    pub(in crate::ui) trigger_params: Vec<ParamEditorField>,
    pub(in crate::ui) trigger_last_focused_param: Option<usize>,
    pub(in crate::ui) trigger_settings_json_input: Entity<TextInput>,
    /// Private targets (hidden chats) picked in the open form: they join the flow's
    /// `private_targets` while bound.
    pub(in crate::ui) form_private_picks: Vec<String>,
    pub(in crate::ui) timer_interval_input: Entity<TextInput>,
    pub(in crate::ui) timer_cron_input: Entity<TextInput>,
    // Guard & Condition inspector fields
    pub(in crate::ui) cooldown_input: Entity<TextInput>,
    pub(in crate::ui) streak_input: Entity<TextInput>,
    pub(in crate::ui) allow_targets_input: Entity<TextInput>,
    pub(in crate::ui) deny_targets_input: Entity<TextInput>,
    pub(in crate::ui) quiet_start_input: Entity<TextInput>,
    pub(in crate::ui) quiet_end_input: Entity<TextInput>,
    pub(in crate::ui) cond_mode: ConditionCombinator,
    pub(in crate::ui) cond_rules: Vec<ConditionRuleEditor>,
    // QuotaRouter inspector fields
    pub(in crate::ui) reserve_5h_input: Entity<TextInput>,
    pub(in crate::ui::editor) form_reserve_5h_initial: String,
    pub(in crate::ui) form_keep_awake: bool,
    pub(in crate::ui) form_agents: Vec<AgentCandidate>,
    // Agent & Fast AI Router inspector fields
    pub(in crate::ui) prompt_input: Entity<PromptInput>,
    pub(in crate::ui) form_agent_selection: AgentSelection,
    /// The block's own model and effort; `None` — as in the agent's settings.
    pub(in crate::ui) form_model: Option<String>,
    pub(in crate::ui) form_effort: Option<String>,
    /// What each agent offers for a block (its last check), read once per inspector opening.
    pub(in crate::ui) agent_choices: RefCell<HashMap<String, inspector::AgentChoices>>,
    pub(in crate::ui) form_sandbox: SandboxProfile,
    pub(in crate::ui) form_allow_git_push: bool,
    pub(in crate::ui) agent_protected_branches_input: Entity<TextInput>,
    pub(in crate::ui) agent_max_turns_input: Entity<TextInput>,
    pub(in crate::ui) agent_timeout_input: Entity<TextInput>,
    pub(in crate::ui) form_reuse_session: bool,
    pub(in crate::ui) form_branches: Vec<String>,
    pub(in crate::ui) form_default_port: String,
    pub(in crate::ui) branch_add_input: Entity<TextInput>,
    // Project Groups editor inputs (Flow Settings)
    pub(in crate::ui) group_name_input: Entity<TextInput>,
    pub(in crate::ui) group_project_path_input: Entity<TextInput>,
    pub(in crate::ui) group_rule_field_input: Entity<TextInput>,
    pub(in crate::ui) group_rule_equals_input: Entity<TextInput>,
    pub(in crate::ui) group_rule_target_project: Option<String>,
    // Approval inspector fields
    pub(in crate::ui) form_approval_mode: ApprovalMode,
    pub(in crate::ui) approval_title_input: Entity<TextInput>,
    pub(in crate::ui) approval_channel_input: Entity<TextInput>,
    pub(in crate::ui) approval_target_input: Entity<TextInput>,
    pub(in crate::ui) approval_body_input: Entity<TextInput>,
    pub(in crate::ui) form_allow_edit: bool,
    // PluginAction inspector fields (schema-driven + raw JSON fallback)
    pub(in crate::ui) action_params: Vec<ParamEditorField>,
    pub(in crate::ui) action_last_focused_param: Option<usize>,
    pub(in crate::ui) action_raw_json_mode: bool,
    pub(in crate::ui) action_raw_json_input: Entity<TextInput>,
    /// The approval card's target and channel set by the target picker (`None` — as saved).
    pub(in crate::ui) form_action_templates: Option<(Option<String>, Option<String>)>,
    // FluxOp inspector fields (Notify / ProjectCheck / GitWorktree)
    pub(in crate::ui) fluxop_primary_input: Entity<TextInput>,
    pub(in crate::ui) fluxop_secondary_input: Entity<TextInput>,
    pub(in crate::ui) fluxop_bool_flag: bool,
    // Inline draft editors per pending approval id + their normalized initial text.
    pub(in crate::ui) draft_edits: HashMap<String, Entity<PromptInput>>,
    pub(in crate::ui::editor) draft_initial_texts: HashMap<String, String>,
    pub(in crate::ui::editor) _subs: Vec<Subscription>,
}
