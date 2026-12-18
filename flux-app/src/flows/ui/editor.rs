//! Full-bleed visual Automations workspace on GPUI (ADR-045, Parts 3a & 3b — Viewing & Editing).
//!
//! Composition matching the approved design spec (`zen-studio.html`, `Design System.md`):
//! - Full-bleed interactive node canvas (`canvas_view.rs`, `geometry.rs`) with pan/zoom/pinch,
//!   node dragging, port-to-port wire drawing with cycle protection, mid-wire `+` insert and `×`
//!   disconnect on hover, and auto-layout ("Align").
//! - Unified block catalog (`catalog.rs`) powering drag-and-drop / click-to-add from the left
//!   sidebar "Blocks" tab and the centered `+ Block` / mid-wire `+` block picker modal.
//! - Right slide-in Inspector (`inspector.rs`) bound strictly to the selected node with full
//!   editors for Fast AI Router branches, Quiet Hours & `Guard.condition` rules, `FluxOp::Notify`,
//!   plugin tool/trigger JSON-schema parameters, live Data (I/O), and Duplicate / Delete actions.
//! - Per-flow Undo/Redo (`⌘Z` / `⇧⌘Z`), grounded bottom Pulse ("Пульт"), and floating dock.

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::rc::Rc;
#[cfg(feature = "scenario")]
use std::time::SystemTime;
use std::time::{Duration, Instant};

use flux_flow::model::DEFAULT_STALE_AFTER_SECS;
use flux_flow::{
    AgentCandidate, AgentSelection, ApprovalMode, ApprovalResolution, Condition, EdgeId, Flow,
    FlowId, FlowScope, FluxOpConfig, NodeId, NodeKind, PausePolicy, ProjectEntry, ProjectGroup,
    ProjectRouteRule, QuietHours, RunId, RunStatus, SandboxProfile, TIMER_CRON_TRIGGER,
    TIMER_PLUGIN_ID,
};
use gpui::{
    AnyElement, App, AppContext as _, Bounds, Context, Entity, FocusHandle, Focusable, FontWeight,
    Hsla, IntoElement, KeyBinding, MouseButton, Pixels, Point, Render, ScrollHandle, Subscription,
    Task, Window, actions, div, prelude::*, px,
};
use serde_json::{Map, Value};

use crate::agents::LatestLimits;
use crate::base::components as ui;
use crate::base::dialog::Dialog;
use crate::base::icons::{IconName, icon};
use crate::base::input::{InputEvent, TextInput};
use crate::base::prompt_input::{PromptInput, PromptInputEvent};
use crate::base::settings::UiStyle;
use crate::base::theme::{self, Theme, UiColors};
use crate::base::{agent_registry, motion};
use crate::flows::service::{self, FlowsModel, LiveNodeState};
use crate::flows::templates::{TemplateKind, create_blank_flow, create_template_flow};
use crate::flows::view::ai_builder::AiBuilderMode;
use crate::flows::view::builder_chat::BuilderChat;
use crate::flows::view::catalog::{
    CatalogItem, SchemaValueKind, collect_block_catalog, load_tool_schema_properties,
    load_trigger_schema_properties, plugin_display_name,
};
use crate::flows::view::geometry::{
    CanvasCamera, ConnectReject, NODE_WIDTH, Pt, Rect, ViewportInsets, WireCubic, ZOOM_STEP,
    auto_layout_flow, connect_nodes, delete_node, disconnect_edge, duplicate_node,
    flow_content_bounds, insert_node_on_edge, primary_output_port, unique_node_id,
};
use crate::flows::view::{
    builder_chat, canvas_view, catalog, groups, inspector, list_menu, targets,
};
use crate::i18n::{tr, trf};
use flux_plugin::automation::AutomationTarget;

const MAX_UNDO_STEPS: usize = 50;

actions!(
    flows,
    [
        /// ⇧⌘2 (Windows: Alt+Shift+2): toggles the full-content Automations workspace mode.
        Toggle,
        /// Opens the Automations view without closing it if already open (notifications).
        Open,
        /// ⌘Z (Windows: Ctrl+Z): undoes the last workflow graph edit.
        Undo,
        /// ⇧⌘Z (Windows: Ctrl+Shift+Z): redoes an undone workflow graph edit.
        Redo,
        /// Backspace / Delete: removes the currently selected block on the canvas.
        DeleteSelected,
        /// ⌘D (Windows: Ctrl+D): duplicates the currently selected block on the canvas.
        DuplicateSelected,
        /// Esc: closes block picker, cancels wire drag, or closes the inspector.
        Cancel,
        /// Up arrow inside the block picker modal.
        PickerUp,
        /// Down arrow inside the block picker modal.
        PickerDown,
        /// Enter inside the block picker modal.
        PickerConfirm,
    ]
);

/// Registers the Automations keyboard shortcuts (macOS & Windows via `base/keymap.rs`).
pub fn init(cx: &mut App) {
    crate::base::keymap::bind_keys(
        cx,
        [
            KeyBinding::new("cmd-shift-2", Toggle, Some("Workspace")),
            // macOS delivers ⇧⌘2 as cmd-@ on US layouts and cmd-" on Russian layouts.
            KeyBinding::new("cmd-@", Toggle, Some("Workspace")),
            KeyBinding::new("cmd-\"", Toggle, Some("Workspace")),
            KeyBinding::new("cmd-z", Undo, Some("FlowsCanvas")),
            KeyBinding::new("cmd-shift-z", Redo, Some("FlowsCanvas")),
            KeyBinding::new("cmd-y", Redo, Some("FlowsCanvas")),
            KeyBinding::new("backspace", DeleteSelected, Some("FlowsCanvas")),
            KeyBinding::new("delete", DeleteSelected, Some("FlowsCanvas")),
            KeyBinding::new("cmd-d", DuplicateSelected, Some("FlowsCanvas")),
            KeyBinding::new("cmd-backspace", list_menu::DeleteFlow, Some("FlowsCanvas")),
            KeyBinding::new("escape", Cancel, Some("FlowsCanvas")),
            KeyBinding::new("cmd-a", groups::SelectAllNodes, Some("FlowsCanvas")),
            KeyBinding::new("cmd-g", groups::GroupSelection, Some("FlowsCanvas")),
            KeyBinding::new("cmd-shift-g", groups::Ungroup, Some("FlowsCanvas")),
            KeyBinding::new("enter", groups::ConfirmZoneRename, Some("FlowsZoneRename")),
            KeyBinding::new("escape", groups::CancelZoneRename, Some("FlowsZoneRename")),
            KeyBinding::new("escape", Cancel, Some("FlowsPicker")),
            KeyBinding::new("up", PickerUp, Some("FlowsPicker")),
            KeyBinding::new("down", PickerDown, Some("FlowsPicker")),
            KeyBinding::new("enter", PickerConfirm, Some("FlowsPicker")),
        ],
    );
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum LeftTab {
    Flows,
    Blocks,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum InspectorTab {
    Settings,
    Data,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum PulseTab {
    Approvals,
    Runs,
    Queue,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum PulseRightView {
    Approvals,
    QueueDigest,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum PausePolicyChoice {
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

    pub(super) fn label(self) -> &'static str {
        match self {
            Self::QueueAndRun => tr("Queue and run"),
            Self::WaitUntilStale => tr("Wait 30 min, then digest"),
            Self::DropWhilePaused => tr("Skip while paused"),
        }
    }
}

/// Top-level combinator for the Guard condition editor.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum ConditionCombinator {
    None,
    All,
    Any,
    /// Preserves complex externally authored nested conditions (e.g. `Condition::Not`) verbatim
    /// until the user explicitly switches modes.
    CustomPreserved(Condition),
}

/// Leaf operator offered in the Guard condition editor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ConditionOpChoice {
    Contains,
    Equals,
    NotEquals,
    In,
    Exists,
}

impl ConditionOpChoice {
    pub(super) const ALL: &'static [Self] = &[
        Self::Contains,
        Self::Equals,
        Self::NotEquals,
        Self::In,
        Self::Exists,
    ];

    pub(super) fn label(self) -> &'static str {
        match self {
            Self::Contains => tr("contains"),
            Self::Equals => tr("equals"),
            Self::NotEquals => tr("not equals"),
            Self::In => tr("in list"),
            Self::Exists => tr("exists"),
        }
    }
}

/// One editable leaf rule inside the Guard condition editor.
pub(super) struct ConditionRuleEditor {
    pub field_input: Entity<TextInput>,
    pub op: ConditionOpChoice,
    pub value_input: Entity<TextInput>,
    /// Original parsed leaf condition & normalized initial texts so editing unrelated Guard fields
    /// (like cooldown) never alters string-vs-number JSON types on untouched rules.
    original: Option<Condition>,
    initial_field: String,
    initial_op: ConditionOpChoice,
    initial_value: String,
    _subs: Vec<Subscription>,
}

/// One schema-driven parameter editor for a plugin trigger or plugin tool action.
pub(super) struct ParamEditorField {
    pub name: String,
    pub description: String,
    pub kind: SchemaValueKind,
    pub required: bool,
    pub input: Entity<TextInput>,
    /// Original JSON value & initial formatted text so untouched parameters preserve exact types
    /// and empty optional keys until explicitly edited.
    original: Option<Value>,
    initial_text: String,
    _sub: Subscription,
}

/// The plugins' targets by plugin id (plugin API 0.9).
type TargetsByPlugin = HashMap<String, Vec<AutomationTarget>>;

/// Cached grouped block catalog avoiding per-render disk reads of plugin tool schemas.
struct CatalogCacheEntry {
    plugin_gen: u64,
    lang: &'static str,
    accent: Hsla,
    island: Hsla,
    groups: Vec<(String, Vec<CatalogItem>)>,
}

/// Active single-gesture interaction on the canvas / overlays (guarantees zero drag conflicts).
pub(super) enum CanvasInteraction {
    Pan(PanDrag),
    NodeDrag(NodeDrag),
    WireDraw(WireDraw),
    CatalogDrag(CatalogDrag),
    ZoneDrag(groups::ZoneDrag),
    ZoneResize(groups::ZoneResize),
    Marquee(groups::Marquee),
}

/// Active canvas pan drag gesture state.
#[derive(Debug, Clone, Copy)]
pub(super) struct PanDrag {
    pub start_window: Point<Pixels>,
    pub orig_pan_x: f32,
    pub orig_pan_y: f32,
    pub moved: bool,
}

/// Active node card drag state (live world preview without writing JSON until mouse-up).
#[derive(Debug, Clone)]
pub(super) struct NodeDrag {
    pub node_id: NodeId,
    pub start_window: Point<Pixels>,
    pub orig_pos: Pt,
    pub current_pos: Pt,
    pub moved: bool,
    /// The other selected blocks moving along, with their positions at the start.
    pub companions: Vec<(NodeId, Pt)>,
}

/// Active wire creation gesture dragged from an output port.
#[derive(Debug, Clone)]
pub(super) struct WireDraw {
    pub from_node: NodeId,
    pub from_port: String,
    pub from_color: Hsla,
    pub start_world: Pt,
    pub cursor_world: Pt,
    pub snap_target: Option<NodeId>,
    pub invalid_target: Option<(NodeId, ConnectReject)>,
}

/// Active drag-and-drop of a block from the left sidebar "Blocks" tab onto the canvas.
#[derive(Debug, Clone)]
pub(super) struct CatalogDrag {
    pub item_id: String,
    pub title: String,
    pub source: String,
    pub icon: IconName,
    pub color: Hsla,
    pub start_window: Point<Pixels>,
    pub cursor_window: Point<Pixels>,
    pub moved: bool,
}

/// Per-flow bounded Undo / Redo snapshot stack.
#[derive(Default)]
pub(super) struct UndoHistory {
    past: Vec<Flow>,
    future: Vec<Flow>,
}

impl UndoHistory {
    fn push(&mut self, before: Flow) {
        self.past.push(before);
        if self.past.len() > MAX_UNDO_STEPS {
            self.past.remove(0);
        }
        self.future.clear();
    }
}

/// Brief non-modal canvas notice (e.g. cycle rejected, block inserted, layout aligned).
struct CanvasNotice {
    text: String,
    is_error: bool,
    _clear_task: Task<()>,
}

/// Visual trace badge attached to one node during live execution, Dry Run, or run inspection.
#[derive(Debug, Clone)]
pub(super) struct NodeTraceBadge {
    pub state: LiveNodeState,
    pub label: String,
}

/// Unified trace overlay rendered on canvas nodes and wires.
#[derive(Debug, Clone)]
pub(super) struct ResolvedTrace {
    pub run_id: Option<RunId>,
    pub is_dry_run: bool,
    pub running: bool,
    pub selected_agent: Option<String>,
    pub nodes: HashMap<NodeId, NodeTraceBadge>,
    pub edges: HashSet<EdgeId>,
}

/// Smooth spring glide for an Automations overlay panel (0.0 closed ↔ 1.0 open), following
/// `motion::SMOOTH`, respecting `motion::enabled()`, and emitting strictly 0 frames once settled.
#[derive(Debug, Clone, Copy)]
struct PanelGlide {
    open: bool,
    from: f32,
    to: f32,
    since: Instant,
}

impl PanelGlide {
    fn new(open: bool) -> Self {
        let v = if open { 1.0 } else { 0.0 };
        Self {
            open,
            from: v,
            to: v,
            since: Instant::now(),
        }
    }

    fn current(&self) -> (f32, bool) {
        if self.from == self.to {
            return (self.to, true);
        }
        let (t, done) = motion::SMOOTH.at(self.since.elapsed());
        if done {
            (self.to, true)
        } else {
            (motion::lerp(self.from, self.to, t), false)
        }
    }

    fn sample(&mut self, open: bool, window: &Window) -> f32 {
        if self.open != open {
            let (cur, _) = self.current();
            self.open = open;
            self.to = if open { 1.0 } else { 0.0 };
            if motion::enabled() {
                self.from = cur;
                self.since = Instant::now();
            } else {
                self.from = self.to;
            }
        }
        if !motion::enabled() || self.from == self.to {
            self.from = self.to;
            return self.to;
        }
        let (val, done) = self.current();
        if done {
            self.from = self.to;
            self.to
        } else {
            window.request_animation_frame();
            val
        }
    }
}

/// Responsive panel geometry shared by canvas fitting and all overlays.
#[derive(Debug, Clone, Copy)]
pub(super) struct OverlayMetrics {
    pub viewport_w: f32,
    pub viewport_h: f32,
    pub margin: f32,
    pub left_w: f32,
    pub inspector_w: f32,
    pub pulse_h: f32,
    pub left_open: bool,
    pub pulse_open: bool,
    pub inspector_open: bool,
    pub left_t: f32,
    pub pulse_t: f32,
    pub inspector_t: f32,
}

impl OverlayMetrics {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn compute(
        viewport_w: f32,
        viewport_h: f32,
        style: UiStyle,
        left_open: bool,
        pulse_open: bool,
        inspector_open: bool,
        left_t: f32,
        pulse_t: f32,
        inspector_t: f32,
    ) -> Self {
        let margin = match style {
            UiStyle::Islands => 12.0,
            UiStyle::Flat => 0.0,
        };
        let left_w = (viewport_w * 0.34).clamp(210.0, 278.0);
        let inspector_w = (viewport_w * 0.42).clamp(248.0, 328.0);
        let pulse_h = (viewport_h * 0.34).clamp(136.0, 212.0);
        Self {
            viewport_w,
            viewport_h,
            margin,
            left_w,
            inspector_w,
            pulse_h,
            left_open,
            pulse_open,
            inspector_open,
            left_t,
            pulse_t,
            inspector_t,
        }
    }

    fn pulse_left_for(self, open_share: f32) -> f32 {
        let open_left = if self.margin > 0.0 {
            self.margin + self.left_w + 10.0
        } else {
            self.left_w
        };
        motion::lerp(self.margin, open_left, open_share.clamp(0.0, 1.0))
    }

    pub(super) fn pulse_left(self) -> f32 {
        self.pulse_left_for(self.left_t)
    }

    pub(super) fn pulse_width(self) -> f32 {
        (self.viewport_w - self.pulse_left() - self.margin).max(160.0)
    }

    /// Right inset for top-center banners (Stop-All & transient canvas notices) so they stay
    /// centered over the visible canvas band without colliding with the open right Inspector.
    pub(super) fn notice_right(self) -> f32 {
        let open_right = if self.margin > 0.0 {
            self.margin + self.inspector_w + 10.0
        } else {
            self.inspector_w
        };
        motion::lerp(self.margin, open_right, self.inspector_t.clamp(0.0, 1.0)) + 8.0
    }

    pub(super) fn canvas_fit_insets(self) -> ViewportInsets {
        let left = if self.left_open {
            self.pulse_left_for(1.0) + 18.0
        } else {
            32.0
        };
        let right = if self.inspector_open {
            self.margin + self.inspector_w + 26.0
        } else {
            32.0
        };
        let top = 62.0;
        let bottom = if self.pulse_open {
            self.margin + self.pulse_h + 62.0
        } else {
            66.0
        };
        ViewportInsets {
            left,
            right,
            top,
            bottom,
        }
    }
}

/// The builder chat's width: wider than the Inspector, a conversation needs the room.
pub(super) fn builder_panel_width(viewport_w: f32) -> f32 {
    (viewport_w * 0.44).clamp(300.0, 440.0)
}

/// Per-window Automations UI observing the app-wide [`FlowsModel`].
pub struct FlowsView {
    pub(super) focus_handle: FocusHandle,
    pub(super) project_root: Option<PathBuf>,
    pub(super) selected_flow: Option<FlowId>,
    loaded_flow: Option<FlowId>,
    pub(super) selected_node: Option<NodeId>,
    /// Several selected blocks (two or more; `selected_node` is then `None`), `groups.rs`.
    pub(super) multi_selection: Vec<NodeId>,
    /// The selected group (`Flow.zones`), its title in edit, and where «New group» goes.
    pub(super) selected_zone: Option<String>,
    pub(super) renaming_zone: Option<String>,
    pub(super) zone_title_input: Entity<TextInput>,
    pub(super) zone_rename_focus_out: Option<Subscription>,
    pub(super) new_zone_point: Option<Pt>,
    pub(super) loading_form: bool,
    pub(super) dirty: bool,
    pub(super) autonomy_revoked_notice: bool,
    // Undo / Redo per flow + transient canvas feedback banner.
    pub(super) undo_histories: HashMap<FlowId, UndoHistory>,
    /// The menu of the right button over a row of «My automations».
    pub(super) list_menu: Option<list_menu::ListMenu>,
    canvas_notice: Option<CanvasNotice>,
    // Canvas camera, single-gesture interaction, and hit caches.
    pub(super) camera: CanvasCamera,
    needs_fit: bool,
    pub(super) interaction: Option<CanvasInteraction>,
    pub(super) hovered_edge: Option<EdgeId>,
    pub(super) hovered_wire_actions_rect: Rc<RefCell<Option<(EdgeId, Rect)>>>,
    pub(super) viewport_bounds: Rc<Cell<Bounds<Pixels>>>,
    pub(super) measured_heights: Rc<RefCell<HashMap<NodeId, f32>>>,
    pub(super) wire_hit_cache: Rc<RefCell<Vec<(EdgeId, WireCubic)>>>,
    pub(super) node_hit_rects: Rc<RefCell<Vec<Rect>>>,
    pub(super) node_world_rects: Rc<RefCell<Vec<(NodeId, Rect)>>>,
    pub(super) pulse_phase: f32,
    pulse_ticker: Option<Task<()>>,
    // Overlay states, Block Picker modal, and smooth open/collapse glides.
    pub(super) left_menu_open: bool,
    pub(super) left_tab: LeftTab,
    pub(super) inspector_open: bool,
    pub(super) inspector_tab: InspectorTab,
    pub(super) leaving_inspector_node: Option<NodeId>,
    pub(super) pulse_open: bool,
    pub(super) pulse_tab: PulseTab,
    pub(super) pulse_right_view: PulseRightView,
    left_glide: PanelGlide,
    pulse_glide: PanelGlide,
    inspector_glide: PanelGlide,
    pub(super) highlighted_run: Option<RunId>,
    pub(super) picker_open: bool,
    pub(super) picker_insert_edge: Option<EdgeId>,
    pub(super) picker_selected: usize,
    pub(super) picker_scroll_handle: ScrollHandle,
    pub(super) picker_needs_scroll: Cell<bool>,
    /// The open «Choose a chat…» list (plugin API 0.9).
    pub(super) target_picker: Option<targets::TargetPicker>,
    pub(super) target_search_input: Entity<TextInput>,
    /// The plugins' targets the canvas chips name, by `FlowsModel::targets_gen`.
    pub(super) targets_cache: RefCell<Option<(u64, TargetsByPlugin)>>,
    pub(super) picker_search_input: Entity<TextInput>,
    // Workflow builder chat panel ("Build with Claude / Gemini", `builder_chat`)
    pub(super) ai_builder_open: bool,
    /// Before a chat's first message: edit the open workflow or make a new one.
    pub(super) ai_builder_mode: AiBuilderMode,
    /// The first message, in the panel's empty state.
    pub(super) ai_builder_input: Entity<TextInput>,
    pub(super) ai_builder_error: Option<String>,
    /// One builder chat per workflow while Flux runs.
    pub(super) builder_chats: HashMap<FlowId, BuilderChat>,
    /// The chat of a new workflow before its first version created it.
    pub(super) builder_new: Option<BuilderChat>,
    /// An agent step's chat in the builder's panel («Chat ↗»).
    pub(super) step_chat: Option<builder_chat::StepChat>,
    /// The panel shows `builder_new` (until the user selects a workflow).
    pub(super) builder_show_new: bool,
    builder_glide: PanelGlide,
    needs_canvas_focus: bool,
    catalog_cache: RefCell<Option<CatalogCacheEntry>>,
    // Shared & per-node Inspector inputs (bound strictly to `selected_node` / Flow Settings).
    pub(super) name_input: Entity<TextInput>,
    pub(super) form_scope: FlowScope,
    pub(super) node_title_input: Entity<TextInput>,
    pub(super) blocks_search_input: Entity<TextInput>,
    pub(super) dry_run_input: Entity<TextInput>,
    // Trigger inspector fields
    pub(super) form_trigger_plugin: String,
    pub(super) form_trigger_id: String,
    pub(super) form_filter_self: bool,
    pub(super) form_pause_policy: PausePolicyChoice,
    pub(super) trigger_stale_mins_input: Entity<TextInput>,
    pub(super) trigger_coalesce_input: Entity<TextInput>,
    pub(super) trigger_params: Vec<ParamEditorField>,
    pub(super) trigger_last_focused_param: Option<usize>,
    pub(super) trigger_settings_json_input: Entity<TextInput>,
    /// Private targets (hidden chats) picked in the open form: they join the flow's
    /// `private_targets` while bound.
    pub(super) form_private_picks: Vec<String>,
    pub(super) timer_interval_input: Entity<TextInput>,
    pub(super) timer_cron_input: Entity<TextInput>,
    // Guard & Condition inspector fields
    pub(super) cooldown_input: Entity<TextInput>,
    pub(super) streak_input: Entity<TextInput>,
    pub(super) allow_targets_input: Entity<TextInput>,
    pub(super) deny_targets_input: Entity<TextInput>,
    pub(super) quiet_start_input: Entity<TextInput>,
    pub(super) quiet_end_input: Entity<TextInput>,
    pub(super) cond_mode: ConditionCombinator,
    pub(super) cond_rules: Vec<ConditionRuleEditor>,
    // QuotaRouter inspector fields
    pub(super) reserve_5h_input: Entity<TextInput>,
    form_reserve_5h_initial: String,
    pub(super) form_keep_awake: bool,
    pub(super) form_agents: Vec<AgentCandidate>,
    // Agent & Fast AI Router inspector fields
    pub(super) prompt_input: Entity<PromptInput>,
    pub(super) form_agent_selection: AgentSelection,
    /// The block's own model and effort; `None` — as in the agent's settings.
    pub(super) form_model: Option<String>,
    pub(super) form_effort: Option<String>,
    /// What each agent offers for a block (its last check), read once per inspector opening.
    pub(super) agent_choices: RefCell<HashMap<String, inspector::AgentChoices>>,
    pub(super) form_sandbox: SandboxProfile,
    pub(super) form_allow_git_push: bool,
    pub(super) agent_protected_branches_input: Entity<TextInput>,
    pub(super) agent_max_turns_input: Entity<TextInput>,
    pub(super) agent_timeout_input: Entity<TextInput>,
    pub(super) form_reuse_session: bool,
    pub(super) form_branches: Vec<String>,
    pub(super) form_default_port: String,
    pub(super) branch_add_input: Entity<TextInput>,
    // Project Groups editor inputs (Flow Settings)
    pub(super) group_name_input: Entity<TextInput>,
    pub(super) group_project_path_input: Entity<TextInput>,
    pub(super) group_rule_field_input: Entity<TextInput>,
    pub(super) group_rule_equals_input: Entity<TextInput>,
    pub(super) group_rule_target_project: Option<String>,
    // Approval inspector fields
    pub(super) form_approval_mode: ApprovalMode,
    pub(super) approval_title_input: Entity<TextInput>,
    pub(super) approval_channel_input: Entity<TextInput>,
    pub(super) approval_target_input: Entity<TextInput>,
    pub(super) approval_body_input: Entity<TextInput>,
    pub(super) form_allow_edit: bool,
    // PluginAction inspector fields (schema-driven + raw JSON fallback)
    pub(super) action_params: Vec<ParamEditorField>,
    pub(super) action_last_focused_param: Option<usize>,
    pub(super) action_raw_json_mode: bool,
    pub(super) action_raw_json_input: Entity<TextInput>,
    /// The approval card's target and channel set by the target picker (`None` — as saved).
    pub(super) form_action_templates: Option<(Option<String>, Option<String>)>,
    // FluxOp inspector fields (Notify / ProjectCheck / GitWorktree)
    pub(super) fluxop_primary_input: Entity<TextInput>,
    pub(super) fluxop_secondary_input: Entity<TextInput>,
    pub(super) fluxop_bool_flag: bool,
    // Inline draft editors per pending approval id + their normalized initial text.
    pub(super) draft_edits: HashMap<String, Entity<TextInput>>,
    draft_initial_texts: HashMap<String, String>,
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
        let node_title_input = cx.new(|cx| TextInput::new(tr("Block title"), cx));
        let zone_title_input = cx.new(|cx| TextInput::new(tr("Group title"), cx).compact());
        let blocks_search_input = cx.new(|cx| TextInput::new(tr("Search blocks…"), cx));
        let picker_search_input = cx.new(|cx| TextInput::new(tr("Search blocks…"), cx));
        let target_search_input = cx.new(|cx| TextInput::new(tr("Search chats…"), cx));
        let ai_builder_input =
            cx.new(|cx| TextInput::new(tr("Describe what this automation should do…"), cx));
        let prompt_input = cx.new(|cx| PromptInput::new(tr("Instructions for the agent…"), cx));
        let cooldown_input = cx.new(|cx| TextInput::new("60", cx));
        let streak_input = cx.new(|cx| TextInput::new("3", cx));
        let allow_targets_input =
            cx.new(|cx| TextInput::new(tr("All allowed (comma-separated)"), cx));
        let deny_targets_input = cx.new(|cx| TextInput::new(tr("None (comma-separated)"), cx));
        let quiet_start_input = cx.new(|cx| TextInput::new("23:00", cx));
        let quiet_end_input = cx.new(|cx| TextInput::new("09:00", cx));
        let reserve_5h_input = cx.new(|cx| TextInput::new("25", cx));
        let dry_run_input =
            cx.new(|cx| TextInput::new(tr("Sample message for Dry Run (optional)"), cx));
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
        subs.push(
            cx.subscribe(&blocks_search_input, |_, _, _: &InputEvent, cx| {
                cx.notify();
            }),
        );
        subs.push(
            cx.subscribe(&picker_search_input, |this, _, _: &InputEvent, cx| {
                this.picker_selected = 0;
                cx.notify();
            }),
        );
        subs.push(
            cx.subscribe(&target_search_input, |this, _, _: &InputEvent, cx| {
                if let Some(picker) = &mut this.target_picker {
                    picker.selected = 0;
                    picker.needs_scroll.set(true);
                }
                cx.notify();
            }),
        );
        subs.push(
            cx.subscribe(&prompt_input, |this, _, event: &PromptInputEvent, cx| {
                if matches!(event, PromptInputEvent::Changed) {
                    this.on_form_edited(cx);
                }
            }),
        );
        subs.push(cx.observe_global::<LatestLimits>(|_, cx| cx.notify()));
        if let Some(region) = crate::base::region_guard::global(cx) {
            subs.push(cx.observe(&region, |_, _, cx| cx.notify()));
        }
        if let Some(model) = service::global(cx) {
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
            canvas_notice: None,
            camera: CanvasCamera::default(),
            needs_fit: true,
            interaction: None,
            hovered_edge: None,
            hovered_wire_actions_rect: Rc::new(RefCell::new(None)),
            viewport_bounds: Rc::new(Cell::new(Bounds::default())),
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
            pulse_open: true,
            pulse_tab: PulseTab::Approvals,
            pulse_right_view: PulseRightView::Approvals,
            left_glide: PanelGlide::new(true),
            pulse_glide: PanelGlide::new(true),
            inspector_glide: PanelGlide::new(false),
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
            builder_chats: HashMap::new(),
            builder_new: None,
            step_chat: None,
            builder_show_new: false,
            builder_glide: PanelGlide::new(false),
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

    pub(super) fn is_any_text_input_focused(&self, window: &Window, cx: &App) -> bool {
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
            &self.ai_builder_input,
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
        if fixed_focused || self.prompt_input.focus_handle(cx).is_focused(window) {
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

    // --- Scenario helpers ---

    /// Scenario helper: creates a built-in template flow and optionally enables it.
    #[cfg(feature = "scenario")]
    pub fn scenario_create_template(
        &mut self,
        kind: TemplateKind,
        enable: bool,
        cx: &mut Context<Self>,
    ) -> Option<FlowId> {
        let model = service::global(cx)?;
        let existing: Vec<FlowId> = model
            .read(cx)
            .snapshot()
            .flows
            .iter()
            .map(|f| f.id.clone())
            .collect();
        let agent_ids: Vec<String> = crate::base::agent_registry::enabled_factories(cx)
            .into_iter()
            .map(|f| f.descriptor().id.as_str().to_string())
            .collect();
        let mut flow = create_template_flow(kind, &existing, self.project_root.clone(), &agent_ids);
        flow.enabled = enable;
        let id = flow.id.clone();
        self.selected_flow = Some(id.clone());
        self.loaded_flow = None;
        self.selected_node = None;
        self.reset_canvas_selection();
        self.inspector_open = false;
        self.highlighted_run = None;
        self.dirty = false;
        self.autonomy_revoked_notice = false;
        self.measured_heights.borrow_mut().clear();
        self.needs_fit = true;
        model.update(cx, |m, cx| m.save_flow(flow, cx));
        cx.notify();
        Some(id)
    }

    /// Scenario helper: creates a Telegram responder bound to a synthetic hidden chat (`hidden:demo`)
    /// so headless scenarios can verify private inspector hints and Pulse hidden-chat indicators.
    #[cfg(feature = "scenario")]
    pub fn scenario_create_private_telegram(
        &mut self,
        enable: bool,
        cx: &mut Context<Self>,
    ) -> Option<FlowId> {
        let model = service::global(cx)?;
        let existing: Vec<FlowId> = model
            .read(cx)
            .snapshot()
            .flows
            .iter()
            .map(|f| f.id.clone())
            .collect();
        let agent_ids: Vec<String> = crate::base::agent_registry::enabled_factories(cx)
            .into_iter()
            .map(|f| f.descriptor().id.as_str().to_string())
            .collect();
        let mut flow = create_template_flow(
            TemplateKind::TelegramResponder,
            &existing,
            self.project_root.clone(),
            &agent_ids,
        );
        flow.enabled = enable;
        for node in &mut flow.nodes {
            if let NodeKind::Trigger(cfg) = &mut node.kind {
                cfg.settings = serde_json::json!({ "filter": { "chat": "hidden:demo" } });
            }
        }
        flow.private_targets = vec!["hidden:demo".into()];
        flow.sync_private_targets();
        let id = flow.id.clone();
        self.selected_flow = Some(id.clone());
        self.loaded_flow = None;
        self.selected_node = None;
        self.reset_canvas_selection();
        self.inspector_open = false;
        self.highlighted_run = None;
        self.dirty = false;
        self.autonomy_revoked_notice = false;
        self.measured_heights.borrow_mut().clear();
        self.needs_fit = true;
        model.update(cx, |m, cx| m.save_flow(flow, cx));
        cx.notify();
        Some(id)
    }

    /// Scenario helper: creates a blank workflow on the canvas.
    #[cfg(feature = "scenario")]
    pub fn scenario_create_blank(&mut self, cx: &mut Context<Self>) -> Option<FlowId> {
        self.create_blank(cx);
        self.selected_flow.clone()
    }

    /// Scenario helper: opens the block picker modal (optionally in mid-wire insertion mode).
    #[cfg(feature = "scenario")]
    pub fn scenario_open_picker(
        &mut self,
        edge_id: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_block_picker(edge_id.map(EdgeId::new), window, cx);
    }

    /// Scenario helper: closes the block picker modal.
    #[cfg(feature = "scenario")]
    pub fn scenario_close_picker(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.close_block_picker(window, cx);
    }

    /// Scenario helper: spawns a block by catalog ID (or inserts into the active picker edge).
    #[cfg(feature = "scenario")]
    pub fn scenario_add_block(&mut self, catalog_id: &str, cx: &mut Context<Self>) {
        let edge = self.picker_insert_edge.take();
        self.picker_open = false;
        self.spawn_catalog_item(catalog_id, None, edge, cx);
    }

    /// Scenario helper: simulates hovering a wire to display its `+` / `×` controls.
    #[cfg(feature = "scenario")]
    pub fn scenario_hover_edge(&mut self, edge_id: Option<String>, cx: &mut Context<Self>) {
        self.hovered_edge = edge_id.map(EdgeId::new);
        cx.notify();
    }

    /// Scenario helper: connects two ports directly.
    #[cfg(feature = "scenario")]
    pub fn scenario_connect(&mut self, from: &str, port: &str, to: &str, cx: &mut Context<Self>) {
        self.connect_ports(NodeId::from(from), port.to_string(), NodeId::from(to), cx);
    }

    /// Scenario helper: removes an edge by ID.
    #[cfg(feature = "scenario")]
    pub fn scenario_disconnect(&mut self, edge_id: &str, cx: &mut Context<Self>) {
        self.remove_edge(EdgeId::from(edge_id), cx);
    }

    /// Scenario helper: moves a node to explicit world coordinates.
    #[cfg(feature = "scenario")]
    pub fn scenario_move_node(&mut self, node_id: &str, x: f32, y: f32, cx: &mut Context<Self>) {
        self.commit_node_move(NodeId::from(node_id), Pt::new(x, y), cx);
    }

    /// Scenario helper: deletes a node by ID.
    #[cfg(feature = "scenario")]
    pub fn scenario_delete_node(&mut self, node_id: &str, cx: &mut Context<Self>) {
        self.delete_node_by_id(NodeId::from(node_id), cx);
    }

    /// Scenario helper: runs auto-layout ("Align").
    #[cfg(feature = "scenario")]
    pub fn scenario_auto_layout(&mut self, cx: &mut Context<Self>) {
        self.auto_layout_current(cx);
    }

    /// Scenario helper: undoes the last edit.
    #[cfg(feature = "scenario")]
    pub fn scenario_undo(&mut self, cx: &mut Context<Self>) {
        self.undo(cx);
    }

    /// Scenario helper: redoes the last undone edit.
    #[cfg(feature = "scenario")]
    pub fn scenario_redo(&mut self, cx: &mut Context<Self>) {
        self.redo(cx);
    }

    /// Scenario helper: selects a node on the canvas and opens the right inspector on `tab`.
    #[cfg(feature = "scenario")]
    pub fn scenario_select_node(&mut self, node_id: &str, tab: &str, cx: &mut Context<Self>) {
        self.inspector_tab = if tab == "data" {
            InspectorTab::Data
        } else {
            InspectorTab::Settings
        };
        if node_id == "none" {
            self.close_inspector_commit(cx);
        } else if node_id == "flow" {
            self.open_flow_settings(cx);
        } else {
            self.select_node(NodeId::from(node_id), true, cx);
        }
    }

    /// Scenario helper: opens/collapses the left menu or switches between `flows` and `blocks`.
    #[cfg(feature = "scenario")]
    pub fn scenario_set_left(&mut self, open: bool, tab: Option<&str>, cx: &mut Context<Self>) {
        self.left_menu_open = open;
        if let Some(t) = tab {
            self.left_tab = if t == "blocks" {
                LeftTab::Blocks
            } else {
                LeftTab::Flows
            };
        }
        cx.notify();
    }

    /// Scenario helper: opens or collapses the bottom Pulse sheet.
    #[cfg(feature = "scenario")]
    pub fn scenario_set_pulse(&mut self, open: bool, cx: &mut Context<Self>) {
        self.pulse_open = open;
        cx.notify();
    }

    /// Scenario helper: highlights the most recent run of the active flow on the canvas.
    #[cfg(feature = "scenario")]
    pub fn scenario_highlight_latest_run(&mut self, cx: &mut Context<Self>) {
        if let Some(model) = self.model(cx)
            && let Some(entry) = model.read(cx).recent_runs().last().cloned()
        {
            self.highlight_run(entry.flow_id, entry.run_id, cx);
        }
    }

    /// Scenario helper: triggers a Dry Run on the currently selected flow.
    #[cfg(feature = "scenario")]
    pub fn scenario_dry_run(&mut self, cx: &mut Context<Self>) {
        self.trigger_dry_run(cx);
    }

    /// Scenario helper: fits the active flow cleanly into the canvas viewport.
    #[cfg(feature = "scenario")]
    pub fn scenario_fit(&mut self, cx: &mut Context<Self>) {
        self.fit_view(cx);
    }

    /// Scenario helper: zooms to an explicit factor around viewport center.
    #[cfg(feature = "scenario")]
    pub fn scenario_zoom(&mut self, zoom: f32, cx: &mut Context<Self>) {
        let vp = self.viewport_bounds.get();
        let center = Pt::new(
            f32::from(vp.size.width) * 0.5,
            f32::from(vp.size.height) * 0.5,
        );
        self.camera.zoom_around(center, zoom);
        cx.notify();
    }

    #[cfg(feature = "scenario")]
    pub fn scenario_open_ai_builder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open_ai_builder(window, cx);
    }

    #[cfg(feature = "scenario")]
    pub fn scenario_run_ai_builder(
        &mut self,
        prompt: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(builder) = self.visible_builder() {
            // A chat is open: the message goes into it.
            let session = builder.session.clone();
            session.update(cx, |s, cx| {
                s.send(
                    flux_agent::UserInput {
                        text: prompt.to_string(),
                        images: Vec::new(),
                        priority: None,
                    },
                    cx,
                )
            });
            return;
        }
        self.ai_builder_input
            .update(cx, |inp, cx| inp.set_text(prompt, cx));
        self.submit_ai_builder(window, cx);
    }

    #[cfg(feature = "scenario")]
    pub fn scenario_close_ai_builder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.close_ai_builder(window, cx);
    }

    #[cfg(feature = "scenario")]
    pub fn scenario_open_flow_settings(&mut self, cx: &mut Context<Self>) {
        self.open_flow_settings(cx);
    }

    #[cfg(feature = "scenario")]
    pub fn scenario_create_project_group(&mut self, name: &str, cx: &mut Context<Self>) {
        self.create_project_group(name, cx);
    }

    // --- State synchronization, Undo/Redo, and Graph Editing Actions ---

    pub(super) fn model(&self, cx: &App) -> Option<Entity<FlowsModel>> {
        service::global(cx)
    }

    pub(super) fn current_flow(&self, cx: &App) -> Option<Flow> {
        let selected = self.selected_flow.as_ref()?;
        self.model(cx)?
            .read(cx)
            .snapshot()
            .flows
            .iter()
            .find(|f| &f.id == selected)
            .cloned()
    }

    pub(super) fn show_notice(
        &mut self,
        text: impl Into<String>,
        is_error: bool,
        cx: &mut Context<Self>,
    ) {
        let task = cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(2600))
                .await;
            let _ = this.update(cx, |this, cx| {
                this.canvas_notice = None;
                cx.notify();
            });
        });
        self.canvas_notice = Some(CanvasNotice {
            text: text.into(),
            is_error,
            _clear_task: task,
        });
        cx.notify();
    }

    pub(super) fn show_connect_reject_notice(
        &mut self,
        reason: ConnectReject,
        cx: &mut Context<Self>,
    ) {
        let msg = match reason {
            ConnectReject::CycleDetected | ConnectReject::SelfLoop => {
                tr("Cannot create a cycle in the workflow")
            }
            ConnectReject::TargetIsTrigger => tr("Triggers cannot have incoming connections"),
            ConnectReject::DuplicateEdge => tr("These blocks are already connected"),
            ConnectReject::MissingNode => tr("Target block no longer exists"),
        };
        self.show_notice(msg, true, cx);
    }

    pub(super) fn can_undo(&self) -> bool {
        if self.dirty {
            return true;
        }
        self.selected_flow
            .as_ref()
            .and_then(|id| self.undo_histories.get(id))
            .is_some_and(|h| !h.past.is_empty())
    }

    pub(super) fn can_redo(&self) -> bool {
        if self.dirty {
            return false;
        }
        self.selected_flow
            .as_ref()
            .and_then(|id| self.undo_histories.get(id))
            .is_some_and(|h| !h.future.is_empty())
    }

    /// Returns the grouped block catalog from an in-memory cache, rebuilding only when enabled
    /// plugins, UI language, or theme colors change (zero disk reads during render/hover/drag).
    pub(super) fn catalog_groups(&self, ui: UiColors, cx: &App) -> Vec<(String, Vec<CatalogItem>)> {
        let plugin_gen = self
            .model(cx)
            .map_or(0, |m| m.read(cx).plugin_entries_gen());
        let lang = crate::i18n::lang_code();
        {
            let cache = self.catalog_cache.borrow();
            if let Some(entry) = cache.as_ref()
                && entry.plugin_gen == plugin_gen
                && entry.lang == lang
                && entry.accent == ui.accent
                && entry.island == ui.island
            {
                return entry.groups.clone();
            }
        }
        let groups = collect_block_catalog(ui, cx);
        *self.catalog_cache.borrow_mut() = Some(CatalogCacheEntry {
            plugin_gen,
            lang,
            accent: ui.accent,
            island: ui.island,
            groups: groups.clone(),
        });
        groups
    }

    fn find_cached_catalog_item(&self, id: &str, ui: UiColors, cx: &App) -> Option<CatalogItem> {
        self.catalog_groups(ui, cx)
            .into_iter()
            .flat_map(|(_, items)| items)
            .find(|item| item.id == id)
    }

    /// Returns `true` when `local` (canvas-relative screen pixels) falls over any open overlay
    /// panel (left sidebar, right Inspector, or bottom Pulse sheet) in either Islands or Flat style.
    pub(super) fn point_over_overlay(&self, local: Pt, cx: &App) -> bool {
        let vp = self.viewport_bounds.get();
        let vw = f32::from(vp.size.width);
        let vh = f32::from(vp.size.height);
        if vw <= 1.0 || vh <= 1.0 {
            return false;
        }
        let metrics = self.settled_metrics(vw, vh, ui::style(cx));
        if self.left_menu_open && local.x < metrics.pulse_left() {
            return true;
        }
        if self.right_panel_open() && local.x > vw - metrics.notice_right() + 8.0 {
            return true;
        }
        if self.pulse_open && local.y > vh - metrics.margin - metrics.pulse_h {
            return true;
        }
        false
    }

    /// The right slot is taken: the Inspector, or the builder chat in its place.
    pub(super) fn right_panel_open(&self) -> bool {
        self.inspector_open || self.builder_visible()
    }

    /// The panels' geometry with no glide under way.
    fn settled_metrics(&self, vw: f32, vh: f32, style: UiStyle) -> OverlayMetrics {
        let right = self.right_panel_open();
        let mut metrics = OverlayMetrics::compute(
            vw,
            vh,
            style,
            self.left_menu_open,
            self.pulse_open,
            right,
            if self.left_menu_open { 1.0 } else { 0.0 },
            if self.pulse_open { 1.0 } else { 0.0 },
            if right { 1.0 } else { 0.0 },
        );
        if self.builder_visible() {
            metrics.inspector_w = builder_panel_width(vw);
        }
        metrics
    }

    fn push_undo_snapshot(&mut self, flow_id: FlowId, before: Flow) {
        self.undo_histories.entry(flow_id).or_default().push(before);
    }

    /// Commits an atomic structural edit to the active flow with Undo tracking and autonomy checks.
    pub(super) fn mutate_current_flow(
        &mut self,
        cx: &mut Context<Self>,
        mutator: impl FnOnce(&mut Flow) -> bool,
    ) -> bool {
        if self.dirty {
            self.save_current(false, cx);
        }
        let Some(model) = self.model(cx) else {
            return false;
        };
        let Some(before) = self.current_flow(cx) else {
            return false;
        };
        let mut updated = before.clone();
        if !mutator(&mut updated) || updated == before {
            return false;
        }
        if updated.revoke_if_autonomy_invalid() {
            self.form_approval_mode = ApprovalMode::RequireApproval;
            self.autonomy_revoked_notice = true;
        }
        let flow_id = updated.id.clone();
        self.push_undo_snapshot(flow_id, before);
        model.update(cx, |m, cx| m.save_flow(updated.clone(), cx));
        if let Some(nid) = self.selected_node.clone() {
            if updated.node(&nid).is_some() {
                self.load_selected_node_into_inspector(&updated, &nid, cx);
            } else {
                self.selected_node = None;
                self.inspector_open = false;
            }
        }
        self.prune_canvas_selection(&updated, cx);
        cx.notify();
        true
    }

    pub(super) fn undo(&mut self, cx: &mut Context<Self>) {
        let Some(flow_id) = self.selected_flow.clone() else {
            return;
        };
        let Some(model) = self.model(cx) else {
            return;
        };
        let Some(current) = self.current_flow(cx) else {
            return;
        };
        // If there are uncommitted Inspector edits, undo reverts them first (pushing the dirty
        // preview onto redo so ⇧⌘Z restores them cleanly).
        if self.dirty {
            let preview = self.build_updated_flow(&current, cx);
            self.undo_histories
                .entry(flow_id)
                .or_default()
                .future
                .push(preview);
            self.dirty = false;
            self.reload_inspector_from_flow(&current, cx);
            cx.notify();
            return;
        }
        let Some(prev) = self
            .undo_histories
            .get_mut(&flow_id)
            .and_then(|h| h.past.pop())
        else {
            return;
        };
        self.undo_histories
            .entry(flow_id)
            .or_default()
            .future
            .push(current.clone());
        let mut restored = prev;
        if apply_undo_security_invariants(&current, &mut restored) {
            self.autonomy_revoked_notice = true;
            self.form_approval_mode = ApprovalMode::RequireApproval;
        }
        model.update(cx, |m, cx| m.save_flow(restored.clone(), cx));
        self.measured_heights.borrow_mut().clear();
        self.reload_inspector_from_flow(&restored, cx);
        cx.notify();
    }

    pub(super) fn redo(&mut self, cx: &mut Context<Self>) {
        if self.dirty {
            return;
        }
        let Some(flow_id) = self.selected_flow.clone() else {
            return;
        };
        let Some(model) = self.model(cx) else {
            return;
        };
        let Some(current) = self.current_flow(cx) else {
            return;
        };
        let Some(next) = self
            .undo_histories
            .get_mut(&flow_id)
            .and_then(|h| h.future.pop())
        else {
            return;
        };
        self.undo_histories
            .entry(flow_id)
            .or_default()
            .past
            .push(current.clone());
        let mut restored = next;
        if apply_undo_security_invariants(&current, &mut restored) {
            self.autonomy_revoked_notice = true;
            self.form_approval_mode = ApprovalMode::RequireApproval;
        }
        model.update(cx, |m, cx| m.save_flow(restored.clone(), cx));
        self.measured_heights.borrow_mut().clear();
        self.reload_inspector_from_flow(&restored, cx);
        cx.notify();
    }

    fn reload_inspector_from_flow(&mut self, flow: &Flow, cx: &mut Context<Self>) {
        self.loading_form = true;
        self.name_input
            .update(cx, |inp, cx| inp.set_text(&flow.name, cx));
        self.form_approval_mode = if flow.is_full_autonomy_valid() {
            ApprovalMode::FullAutonomy
        } else {
            ApprovalMode::RequireApproval
        };
        self.loading_form = false;
        if let Some(nid) = self.selected_node.clone() {
            if flow.node(&nid).is_some() {
                self.load_selected_node_into_inspector(flow, &nid, cx);
            } else {
                self.selected_node = None;
                self.inspector_open = false;
            }
        }
        self.prune_canvas_selection(flow, cx);
        self.dirty = false;
    }

    pub(super) fn commit_node_move(
        &mut self,
        node_id: NodeId,
        new_pos: Pt,
        cx: &mut Context<Self>,
    ) {
        let x = new_pos.x.round();
        let y = new_pos.y.round();
        self.mutate_current_flow(cx, |flow| {
            let Some(node) = flow.nodes.iter_mut().find(|n| n.id == node_id) else {
                return false;
            };
            if (node.position.x - x).abs() < 0.5 && (node.position.y - y).abs() < 0.5 {
                return false;
            }
            node.position.x = x;
            node.position.y = y;
            true
        });
    }

    pub(super) fn connect_ports(
        &mut self,
        from_node: NodeId,
        from_port: String,
        to_node: NodeId,
        cx: &mut Context<Self>,
    ) {
        let mut outcome: Result<EdgeId, ConnectReject> = Err(ConnectReject::MissingNode);
        self.mutate_current_flow(cx, |flow| {
            outcome = connect_nodes(flow, &from_node, &from_port, &to_node);
            outcome.is_ok()
        });
        if let Err(reason) = outcome {
            self.show_connect_reject_notice(reason, cx);
        }
    }

    pub(super) fn remove_edge(&mut self, edge_id: EdgeId, cx: &mut Context<Self>) {
        if self.hovered_edge.as_ref() == Some(&edge_id) {
            self.hovered_edge = None;
        }
        self.mutate_current_flow(cx, |flow| disconnect_edge(flow, &edge_id));
    }

    pub(super) fn delete_node_by_id(&mut self, node_id: NodeId, cx: &mut Context<Self>) {
        let deleted = self.mutate_current_flow(cx, |flow| delete_node(flow, &node_id));
        if deleted && self.selected_node.as_ref() == Some(&node_id) {
            self.selected_node = None;
            self.inspector_open = false;
            self.measured_heights.borrow_mut().remove(&node_id);
            cx.notify();
        }
    }

    pub(super) fn duplicate_node_by_id(&mut self, node_id: NodeId, cx: &mut Context<Self>) {
        let mut new_id = None;
        let ok = self.mutate_current_flow(cx, |flow| {
            new_id = duplicate_node(flow, &node_id);
            new_id.is_some()
        });
        if ok && let Some(id) = new_id {
            self.select_node(id, true, cx);
        }
    }

    pub(super) fn auto_layout_current(&mut self, cx: &mut Context<Self>) {
        let agent_count = agent_registry::enabled_factories(cx).len().max(1);
        let measured = self.measured_heights.borrow().clone();
        let changed = self.mutate_current_flow(cx, |flow| {
            if flow.nodes.is_empty() {
                return false;
            }
            auto_layout_flow(flow, &measured, agent_count);
            true
        });
        self.fit_view(cx);
        if changed {
            self.show_notice(tr("Layout aligned"), false, cx);
        }
    }

    pub(super) fn open_block_picker(
        &mut self,
        insert_edge: Option<EdgeId>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.picker_open = true;
        self.picker_insert_edge = insert_edge;
        self.picker_selected = 0;
        self.picker_needs_scroll.set(true);
        self.hovered_edge = None;
        self.picker_search_input
            .update(cx, |inp, cx| inp.set_text("", cx));
        let handle = self.picker_search_input.focus_handle(cx);
        window.focus(&handle);
        cx.notify();
    }

    pub(super) fn close_block_picker(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.picker_open {
            return;
        }
        self.picker_open = false;
        self.picker_insert_edge = None;
        window.focus(&self.focus_handle);
        cx.notify();
    }

    // --- AI Workflow Builder ("Build with Claude / Gemini") ---

    /// Opens the builder panel: the selected workflow's chat, or the empty state with the
    /// examples. The Inspector makes way (its edits are kept).
    pub(super) fn open_ai_builder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.picker_open = false;
        self.picker_insert_edge = None;
        if self.inspector_open {
            self.close_inspector_commit(cx);
        }
        self.ai_builder_error = None;
        self.ai_builder_open = true;
        if let Some(builder) = self.visible_builder() {
            builder.chat.read(cx).focus_composer(window, cx);
        } else {
            let has_nodes = self.current_flow(cx).is_some_and(|f| !f.nodes.is_empty());
            self.ai_builder_mode = if has_nodes {
                AiBuilderMode::EditCurrent
            } else {
                AiBuilderMode::CreateNew
            };
            let handle = self.ai_builder_input.focus_handle(cx);
            window.focus(&handle);
        }
        cx.notify();
    }

    /// Hides the builder panel; its chat goes on and comes back with it.
    pub(super) fn close_ai_builder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.ai_builder_open {
            return;
        }
        self.ai_builder_open = false;
        self.ai_builder_error = None;
        self.step_chat = None;
        window.focus(&self.focus_handle);
        cx.notify();
    }

    /// The empty state's «Build workflow»: a chat starts with the request as its first message.
    pub(super) fn submit_ai_builder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.visible_builder().is_some() {
            return;
        }
        let instruction = self.ai_builder_input.read(cx).text().trim().to_string();
        if instruction.is_empty() {
            self.ai_builder_error =
                Some(tr("Describe what you want to automate first.").to_string());
            cx.notify();
            return;
        }
        if self.dirty {
            self.save_current(false, cx);
        }
        self.ai_builder_error = None;
        let mode = self.ai_builder_mode;
        // In an update of its own: the session looks up the window's plugins, which an update
        // of the window (a scenario step) would hold.
        cx.spawn_in(window, async move |this, cx| {
            this.update_in(cx, |this, window, cx| {
                this.start_builder_chat(instruction, mode, window, cx)
            })
            .ok();
        })
        .detach();
    }

    fn filtered_picker_ids(&self, cx: &App) -> Vec<String> {
        let ui = Theme::ui(cx);
        let inserting_wire = self.picker_insert_edge.is_some();
        let query = self.picker_search_input.read(cx).text().to_lowercase();
        let mut ids = Vec::new();
        for (group_name, items) in self.catalog_groups(ui, cx) {
            for item in items {
                if inserting_wire && item.is_trigger {
                    continue;
                }
                if query.is_empty()
                    || item.title.to_lowercase().contains(&query)
                    || item.subtitle.to_lowercase().contains(&query)
                    || item.source.to_lowercase().contains(&query)
                    || group_name.to_lowercase().contains(&query)
                {
                    ids.push(item.id);
                }
            }
        }
        ids
    }

    fn confirm_picker_selection(&mut self, cx: &mut Context<Self>) {
        let ids = self.filtered_picker_ids(cx);
        let Some(chosen) = ids.get(self.picker_selected.min(ids.len().saturating_sub(1))) else {
            return;
        };
        let chosen = chosen.clone();
        let edge = self.picker_insert_edge.take();
        self.picker_open = false;
        self.spawn_catalog_item(&chosen, None, edge, cx);
    }

    /// Instantiates a block from the catalog into the active flow (creating a blank flow if none
    /// exists), either inserting into `insert_edge`, dropping at `drop_world`, or auto-wiring next
    /// to the selected/last block without stacking on top of an existing sibling card.
    pub(super) fn spawn_catalog_item(
        &mut self,
        item_id: &str,
        drop_world: Option<Pt>,
        insert_edge: Option<EdgeId>,
        cx: &mut Context<Self>,
    ) {
        let ui = Theme::ui(cx);
        let Some(item) = self.find_cached_catalog_item(item_id, ui, cx) else {
            return;
        };
        if self.current_flow(cx).is_none() {
            self.create_blank(cx);
        }
        let private = self.current_flow(cx).is_some_and(|flow| flow.private);
        let agent_ids: Vec<String> = crate::base::agent_registry::enabled_factories(cx)
            .into_iter()
            .filter(|f| !private || f.supports_private_sessions())
            .map(|f| f.descriptor().id.as_str().to_string())
            .collect();
        let selected_anchor = self.selected_node.clone();
        let was_empty = self.current_flow(cx).is_some_and(|f| f.nodes.is_empty());

        let mut spawned_id: Option<NodeId> = None;
        let inserted_into_wire = insert_edge.is_some();

        let ok = self.mutate_current_flow(cx, |flow| {
            if let Some(edge_id) = insert_edge {
                let node = item
                    .template
                    .instantiate(flow, Pt::new(0.0, 0.0), &agent_ids);
                spawned_id = insert_node_on_edge(flow, &edge_id, node);
                return spawned_id.is_some();
            }

            let anchor = selected_anchor
                .as_ref()
                .and_then(|id| flow.node(id))
                .or_else(|| flow.nodes.last())
                .cloned();
            let pos = drop_world.unwrap_or_else(|| {
                let base = match &anchor {
                    Some(a) => Pt::new(a.position.x + NODE_WIDTH + 68.0, a.position.y),
                    None => Pt::new(80.0, 120.0),
                };
                non_overlapping_spawn_position(flow, base)
            });
            let mut node = item.template.instantiate(flow, pos, &agent_ids);
            if flow.node(&node.id).is_some() {
                node.id = unique_node_id(flow, node.id.as_str());
            }
            let new_id = node.id.clone();
            flow.nodes.push(node);

            // Auto-wire when clicked (not dragged to a custom spot) and adding a non-trigger block.
            if drop_world.is_none()
                && !item.is_trigger
                && let Some(prev) = anchor
            {
                let out_port = primary_output_port(&prev);
                let _ = connect_nodes(flow, &prev.id, &out_port, &new_id);
            }
            spawned_id = Some(new_id);
            true
        });

        if ok && let Some(nid) = spawned_id {
            self.select_node(nid, true, cx);
            if was_empty || inserted_into_wire {
                self.fit_view(cx);
            }
            if inserted_into_wire {
                self.show_notice(tr("Block inserted into wire"), false, cx);
            }
        }
    }

    fn sync_from_model(&mut self, cx: &mut Context<Self>) {
        let Some(model) = self.model(cx) else {
            return;
        };
        let (flows, approvals) = {
            let snap = model.read(cx).snapshot();
            (snap.flows.clone(), snap.pending_approvals.clone())
        };

        let selected_valid = self
            .selected_flow
            .as_ref()
            .is_some_and(|id| flows.iter().any(|f| &f.id == id));
        if !selected_valid {
            self.selected_flow = flows.first().map(|f| f.id.clone());
            self.loaded_flow = None;
            self.selected_node = None;
            self.reset_canvas_selection();
            self.inspector_open = false;
            self.highlighted_run = None;
            self.dirty = false;
            self.measured_heights.borrow_mut().clear();
            self.needs_fit = true;
        }

        if let Some(selected_id) = &self.selected_flow
            && self.loaded_flow.as_ref() != Some(selected_id)
            && let Some(flow) = flows.iter().find(|f| &f.id == selected_id)
        {
            self.load_flow_header(flow, cx);
            self.needs_fit = true;
        }

        let active_ids: Vec<String> = approvals.iter().map(|a| a.approval_id.clone()).collect();
        self.draft_edits.retain(|id, _| active_ids.contains(id));
        self.draft_initial_texts
            .retain(|id, _| active_ids.contains(id));
        for approval in &approvals {
            if approval.allow_edit && !self.draft_edits.contains_key(&approval.approval_id) {
                let text = approval.draft_text.clone();
                let input = cx.new(|cx| {
                    let mut field = TextInput::new(tr("Draft text"), cx);
                    field.set_text(&text, cx);
                    field
                });
                let initial = input.read(cx).text();
                self.draft_initial_texts
                    .insert(approval.approval_id.clone(), initial);
                self.draft_edits.insert(approval.approval_id.clone(), input);
            }
        }
    }

    /// Sends an approval decision from either Pulse or the floating toast, honoring any inline edits
    /// while preserving original multi-line drafts when untouched.
    pub(super) fn send_approval(&mut self, approval_id: String, cx: &mut Context<Self>) {
        let resolution = match (
            self.draft_edits
                .get(&approval_id)
                .map(|f| f.read(cx).text()),
            self.draft_initial_texts.get(&approval_id),
        ) {
            (Some(text), Some(initial)) if &text != initial => {
                ApprovalResolution::ApproveEdited { edited_text: text }
            }
            _ => ApprovalResolution::Approve,
        };
        if let Some(model) = self.model(cx) {
            model.update(cx, |m, cx| {
                m.resolve_approval(approval_id, resolution, cx);
            });
        }
    }

    pub(super) fn select_flow(&mut self, id: FlowId, cx: &mut Context<Self>) {
        if self.selected_flow.as_ref() == Some(&id) {
            return;
        }
        if self.dirty {
            self.save_current(false, cx);
        }
        // The builder panel follows: the workflow's own chat, or its empty state.
        self.builder_show_new = false;
        self.ai_builder_error = None;
        self.selected_flow = Some(id.clone());
        self.loaded_flow = None;
        self.selected_node = None;
        self.reset_canvas_selection();
        self.inspector_open = false;
        self.highlighted_run = None;
        self.dirty = false;
        self.autonomy_revoked_notice = false;
        self.measured_heights.borrow_mut().clear();
        self.needs_fit = true;
        if let Some(flow) = self.current_flow(cx) {
            self.load_flow_header(&flow, cx);
        }
        cx.notify();
    }

    pub(super) fn close_inspector_commit(&mut self, cx: &mut Context<Self>) {
        if self.dirty {
            self.save_current(false, cx);
        }
        self.inspector_open = false;
        self.selected_node = None;
        self.multi_selection.clear();
        cx.notify();
    }

    pub(super) fn select_node(&mut self, id: NodeId, open_inspector: bool, cx: &mut Context<Self>) {
        let same_node = self.selected_node.as_ref() == Some(&id);
        if self.dirty && !same_node {
            self.save_current(false, cx);
        }
        self.selected_node = Some(id.clone());
        self.multi_selection.clear();
        self.selected_zone = None;
        self.leaving_inspector_node = Some(id.clone());
        if open_inspector {
            self.inspector_open = true;
            let vp = self.viewport_bounds.get();
            if f32::from(vp.size.height) > 1.0 && f32::from(vp.size.height) < 460.0 {
                self.pulse_open = false;
            }
            if f32::from(vp.size.width) > 1.0 && f32::from(vp.size.width) < 700.0 {
                self.left_menu_open = false;
            }
        }
        // Never wipe unsaved Inspector edits when clicking the already-selected card.
        if !(same_node && self.dirty)
            && let Some(flow) = self.current_flow(cx)
        {
            self.load_selected_node_into_inspector(&flow, &id, cx);
        }
        cx.notify();
    }

    pub(super) fn open_flow_settings(&mut self, cx: &mut Context<Self>) {
        if self.dirty && self.selected_node.is_some() {
            self.save_current(false, cx);
        }
        self.selected_node = None;
        self.multi_selection.clear();
        self.leaving_inspector_node = None;
        self.inspector_open = true;
        if let Some(flow) = self.current_flow(cx) {
            self.load_flow_header(&flow, cx);
        }
        let vp = self.viewport_bounds.get();
        if f32::from(vp.size.height) > 1.0 && f32::from(vp.size.height) < 460.0 {
            self.pulse_open = false;
        }
        if f32::from(vp.size.width) > 1.0 && f32::from(vp.size.width) < 700.0 {
            self.left_menu_open = false;
        }
        cx.notify();
    }

    pub(super) fn toggle_pulse(&mut self, cx: &mut Context<Self>) {
        self.pulse_open = !self.pulse_open;
        if self.pulse_open {
            let vp = self.viewport_bounds.get();
            if f32::from(vp.size.height) > 1.0 && f32::from(vp.size.height) < 460.0 {
                self.inspector_open = false;
            }
        }
        cx.notify();
    }

    pub(super) fn highlight_run(&mut self, flow_id: FlowId, run_id: RunId, cx: &mut Context<Self>) {
        let Some(model) = self.model(cx) else {
            return;
        };
        let (flow_exists, failed_node) = {
            let m = model.read(cx);
            let flow = m.snapshot().flows.iter().find(|f| f.id == flow_id);
            let exists = flow.is_some();
            let failed_node = flow.and_then(|flow| {
                let entry = m.recent_runs().iter().find(|r| r.run_id == run_id)?;
                if entry.status != RunStatus::Failed {
                    return None;
                }
                let candidate = m
                    .run_io_for(&run_id)
                    .and_then(|io| {
                        io.steps
                            .iter()
                            .rev()
                            .find(|s| s.error.is_some())
                            .map(|s| s.node_id.clone())
                    })
                    .or_else(|| entry.path.last().cloned())?;
                flow.nodes
                    .iter()
                    .any(|n| n.id == candidate)
                    .then_some(candidate)
            });
            (exists, failed_node)
        };
        if !flow_exists {
            return;
        }
        if self.selected_flow.as_ref() != Some(&flow_id) {
            self.select_flow(flow_id, cx);
        }
        if self.highlighted_run.as_ref() == Some(&run_id) {
            self.highlighted_run = None;
        } else {
            self.highlighted_run = Some(run_id);
            if let Some(node_id) = failed_node {
                self.select_node(node_id, true, cx);
                self.inspector_tab = InspectorTab::Data;
            }
        }
        cx.notify();
    }

    pub(super) fn clear_trace(&mut self, cx: &mut Context<Self>) {
        self.highlighted_run = None;
        if let Some(flow_id) = self.selected_flow.clone()
            && let Some(model) = self.model(cx)
        {
            model.update(cx, |m, cx| m.clear_live_trace(&flow_id, cx));
        }
        cx.notify();
    }

    fn viewport_center(&self) -> Pt {
        let vp = self.viewport_bounds.get();
        let w = f32::from(vp.size.width);
        let h = f32::from(vp.size.height);
        Pt::new(
            if w > 1.0 { w * 0.5 } else { 300.0 },
            if h > 1.0 { h * 0.5 } else { 200.0 },
        )
    }

    pub(super) fn zoom_step(&mut self, zoom_in: bool, cx: &mut Context<Self>) {
        let center = self.viewport_center();
        let next = if zoom_in {
            self.camera.zoom * ZOOM_STEP
        } else {
            self.camera.zoom / ZOOM_STEP
        };
        self.camera.zoom_around(center, next);
        cx.notify();
    }

    pub(super) fn reset_zoom_100(&mut self, cx: &mut Context<Self>) {
        let center = self.viewport_center();
        self.camera.zoom_around(center, 1.0);
        cx.notify();
    }

    pub(super) fn fit_view(&mut self, cx: &mut Context<Self>) {
        let Some(flow) = self.current_flow(cx) else {
            self.camera = CanvasCamera::default();
            cx.notify();
            return;
        };
        let vp = self.viewport_bounds.get();
        let vw = f32::from(vp.size.width);
        let vh = f32::from(vp.size.height);
        if vw <= 1.0 || vh <= 1.0 {
            self.needs_fit = true;
            cx.notify();
            return;
        }
        let style = ui::style(cx);
        let metrics = self.settled_metrics(vw, vh, style);
        let agent_count = agent_registry::enabled_factories(cx).len().max(1);
        let bounds = flow_content_bounds(&flow, &self.measured_heights.borrow(), agent_count);
        self.camera
            .fit_bounds(bounds, vw, vh, metrics.canvas_fit_insets());
        self.needs_fit = false;
        cx.notify();
    }

    // --- Per-Node Inspector Loading & Saving ---

    pub(super) fn load_flow_header(&mut self, flow: &Flow, cx: &mut Context<Self>) {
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

    fn load_selected_node_into_inspector(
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

    pub(super) fn build_schema_param_editors(
        &self,
        mut props: Vec<catalog::SchemaProperty>,
        current_args: &Value,
        cx: &mut Context<Self>,
    ) -> Vec<ParamEditorField> {
        // Also surface any extra keys already present in `arguments_template` when schema exists
        // so user-authored keys are never hidden, dropped, or coerced to strings.
        if !props.is_empty()
            && let Some(obj) = current_args.as_object()
        {
            for (key, val) in obj {
                if !props.iter().any(|p| p.name == *key) {
                    let kind = match val {
                        Value::Bool(_) => SchemaValueKind::Boolean,
                        Value::Number(n) if n.is_i64() || n.is_u64() => SchemaValueKind::Integer,
                        Value::Number(_) => SchemaValueKind::Number,
                        Value::Array(_) | Value::Object(_) => SchemaValueKind::Json,
                        _ => SchemaValueKind::String,
                    };
                    props.push(catalog::SchemaProperty {
                        name: key.clone(),
                        title: String::new(),
                        description: String::new(),
                        kind,
                        required: false,
                        enum_values: Vec::new(),
                    });
                }
            }
        }
        props
            .into_iter()
            .map(|prop| {
                let original = current_args
                    .as_object()
                    .and_then(|m| m.get(&prop.name))
                    .cloned();
                let current_val = original
                    .as_ref()
                    .map(format_param_value)
                    .unwrap_or_default();
                let placeholder = prop.name.clone();
                let input = cx.new(|cx| {
                    let mut ti = TextInput::new(placeholder, cx);
                    ti.set_text(&current_val, cx);
                    ti
                });
                let sub = cx.subscribe(&input, |this, _, _: &InputEvent, cx| {
                    this.on_form_edited(cx);
                });
                ParamEditorField {
                    name: prop.name,
                    description: prop.description,
                    kind: prop.kind,
                    required: prop.required,
                    input,
                    original,
                    initial_text: current_val,
                    _sub: sub,
                }
            })
            .collect()
    }

    pub(super) fn reload_trigger_schema_params(&mut self, cx: &mut Context<Self>) {
        let current = if !self.trigger_params.is_empty() {
            collect_params_json(&self.trigger_params, cx)
        } else {
            serde_json::from_str::<Value>(self.trigger_settings_json_input.read(cx).text().trim())
                .unwrap_or(Value::Object(Map::new()))
        };
        let props =
            load_trigger_schema_properties(&self.form_trigger_plugin, &self.form_trigger_id, cx);
        self.trigger_params = self.build_schema_param_editors(props, &current, cx);
        self.trigger_last_focused_param = None;
    }

    pub(super) fn toggle_action_raw_json_mode(&mut self, cx: &mut Context<Self>) {
        if !self.action_raw_json_mode {
            // Sync field inputs -> raw JSON text before showing raw mode.
            let val = collect_params_json(&self.action_params, cx);
            let s = serde_json::to_string(&val).unwrap_or_else(|_| "{}".into());
            self.loading_form = true;
            self.action_raw_json_input
                .update(cx, |inp, cx| inp.set_text(&s, cx));
            self.loading_form = false;
            self.action_raw_json_mode = true;
        } else {
            // Sync raw JSON text -> field inputs if valid JSON.
            let txt = self.action_raw_json_input.read(cx).text();
            if let Ok(val) = serde_json::from_str::<Value>(txt.trim())
                && let Some(obj) = val.as_object()
            {
                self.loading_form = true;
                for param in &self.action_params {
                    let s = obj
                        .get(&param.name)
                        .map(format_param_value)
                        .unwrap_or_default();
                    param.input.update(cx, |inp, cx| inp.set_text(&s, cx));
                }
                self.loading_form = false;
            }
            self.action_raw_json_mode = false;
        }
        cx.notify();
    }

    // --- Guard Condition Editor Helpers ---

    fn new_condition_rule(
        &self,
        field: &str,
        op: ConditionOpChoice,
        value: &str,
        original: Option<Condition>,
        cx: &mut Context<Self>,
    ) -> ConditionRuleEditor {
        let field_input = cx.new(|cx| {
            let mut ti = TextInput::new("trigger.text", cx);
            ti.set_text(field, cx);
            ti
        });
        let value_input = cx.new(|cx| {
            let mut ti = TextInput::new(tr("Value…"), cx);
            ti.set_text(value, cx);
            ti
        });
        let s1 = cx.subscribe(&field_input, |this, _, _: &InputEvent, cx| {
            this.on_form_edited(cx);
        });
        let s2 = cx.subscribe(&value_input, |this, _, _: &InputEvent, cx| {
            this.on_form_edited(cx);
        });
        ConditionRuleEditor {
            field_input,
            op,
            value_input,
            original,
            initial_field: field.to_string(),
            initial_op: op,
            initial_value: value.to_string(),
            _subs: vec![s1, s2],
        }
    }

    fn load_condition_into_editors(
        &mut self,
        condition: Option<&Condition>,
        cx: &mut Context<Self>,
    ) {
        self.cond_rules.clear();
        let Some(cond) = condition else {
            self.cond_mode = ConditionCombinator::None;
            return;
        };
        match cond {
            Condition::All { conditions } => {
                if let Some(parsed) = parse_leaf_conditions(conditions) {
                    self.cond_mode = ConditionCombinator::All;
                    for ((f, op, v), orig) in parsed.into_iter().zip(conditions.iter()) {
                        self.cond_rules.push(self.new_condition_rule(
                            &f,
                            op,
                            &v,
                            Some(orig.clone()),
                            cx,
                        ));
                    }
                } else {
                    self.cond_mode = ConditionCombinator::CustomPreserved(cond.clone());
                }
            }
            Condition::Any { conditions } => {
                if let Some(parsed) = parse_leaf_conditions(conditions) {
                    self.cond_mode = ConditionCombinator::Any;
                    for ((f, op, v), orig) in parsed.into_iter().zip(conditions.iter()) {
                        self.cond_rules.push(self.new_condition_rule(
                            &f,
                            op,
                            &v,
                            Some(orig.clone()),
                            cx,
                        ));
                    }
                } else {
                    self.cond_mode = ConditionCombinator::CustomPreserved(cond.clone());
                }
            }
            single => {
                if let Some((f, op, v)) = parse_single_leaf_condition(single) {
                    self.cond_mode = ConditionCombinator::All;
                    self.cond_rules.push(self.new_condition_rule(
                        &f,
                        op,
                        &v,
                        Some(single.clone()),
                        cx,
                    ));
                } else {
                    self.cond_mode = ConditionCombinator::CustomPreserved(cond.clone());
                }
            }
        }
    }

    pub(super) fn set_condition_combinator(
        &mut self,
        mode: ConditionCombinator,
        cx: &mut Context<Self>,
    ) {
        self.cond_mode = mode;
        match self.cond_mode {
            ConditionCombinator::None => self.cond_rules.clear(),
            ConditionCombinator::All | ConditionCombinator::Any => {
                if self.cond_rules.is_empty() {
                    let rule = self.new_condition_rule(
                        "trigger.text",
                        ConditionOpChoice::Contains,
                        "",
                        None,
                        cx,
                    );
                    self.cond_rules.push(rule);
                }
            }
            ConditionCombinator::CustomPreserved(_) => {}
        }
        self.on_form_edited(cx);
    }

    pub(super) fn add_condition_rule(&mut self, cx: &mut Context<Self>) {
        if self.cond_rules.len() >= 6 {
            return;
        }
        let rule =
            self.new_condition_rule("trigger.text", ConditionOpChoice::Contains, "", None, cx);
        self.cond_rules.push(rule);
        self.on_form_edited(cx);
    }

    pub(super) fn remove_condition_rule(&mut self, idx: usize, cx: &mut Context<Self>) {
        if idx < self.cond_rules.len() {
            self.cond_rules.remove(idx);
            if self.cond_rules.is_empty() {
                self.cond_mode = ConditionCombinator::None;
            }
            self.on_form_edited(cx);
        }
    }

    // --- Agent Branches Helpers ---

    pub(super) fn add_agent_branch(&mut self, raw: &str, cx: &mut Context<Self>) {
        let clean: String = raw
            .trim()
            .chars()
            .filter(|c| c.is_alphanumeric() || matches!(c, '-' | '_'))
            .flat_map(char::to_lowercase)
            .collect();
        if clean.is_empty() {
            if !raw.trim().is_empty() {
                self.show_notice(
                    tr("Branch name may only contain letters, digits, '-' or '_'"),
                    true,
                    cx,
                );
            }
            return;
        }
        if self.form_branches.contains(&clean) {
            self.show_notice(tr("This branch already exists"), true, cx);
            return;
        }
        self.form_branches.push(clean.clone());
        if self.form_branches.len() == 1 {
            self.form_default_port = clean;
        }
        self.loading_form = true;
        self.branch_add_input.update(cx, |i, cx| i.set_text("", cx));
        self.loading_form = false;
        self.on_form_edited(cx);
    }

    pub(super) fn remove_agent_branch(&mut self, branch: &str, cx: &mut Context<Self>) {
        self.form_branches.retain(|b| b != branch);
        if self.form_branches.is_empty() {
            self.form_default_port = "done".to_string();
        } else if !self.form_branches.contains(&self.form_default_port) {
            self.form_default_port = self.form_branches[0].clone();
        }
        self.on_form_edited(cx);
    }

    // --- Project Groups Helpers (Flow Settings) ---

    pub(super) fn project_groups(&self, cx: &App) -> Vec<ProjectGroup> {
        self.model(cx)
            .map(|m| m.read(cx).snapshot().project_groups.clone())
            .unwrap_or_default()
    }

    fn mutate_project_groups(
        &mut self,
        cx: &mut Context<Self>,
        f: impl FnOnce(&mut Vec<ProjectGroup>),
    ) {
        let Some(model) = self.model(cx) else {
            return;
        };
        let mut groups = model.read(cx).snapshot().project_groups.clone();
        f(&mut groups);
        model.update(cx, |m, cx| m.set_project_groups(groups, cx));
        cx.notify();
    }

    pub(super) fn create_project_group(&mut self, raw_name: &str, cx: &mut Context<Self>) {
        let name = raw_name.trim().to_string();
        if name.is_empty() {
            return;
        }
        let slug: String = name
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() {
                    c.to_ascii_lowercase()
                } else {
                    '-'
                }
            })
            .collect::<String>()
            .trim_matches('-')
            .to_string();
        let base_id = if slug.is_empty() {
            "group".to_string()
        } else {
            slug
        };
        let existing = self.project_groups(cx);
        let mut id = base_id.clone();
        let mut n = 2usize;
        while existing.iter().any(|g| g.id == id) {
            id = format!("{base_id}-{n}");
            n += 1;
        }
        let initial_projects = self
            .project_root
            .as_ref()
            .map(|path| {
                let pname = path
                    .file_name()
                    .map(|f| f.to_string_lossy().into_owned())
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| "project".to_string());
                vec![ProjectEntry {
                    id: pname.to_ascii_lowercase(),
                    name: pname,
                    path: path.clone(),
                }]
            })
            .unwrap_or_default();
        let default_project = initial_projects.first().map(|p| p.id.clone());
        let created_id = id.clone();
        self.mutate_project_groups(cx, move |groups| {
            groups.push(ProjectGroup {
                id,
                name,
                projects: initial_projects,
                rules: Vec::new(),
                default_project,
            });
        });
        self.group_name_input.update(cx, |i, cx| i.set_text("", cx));
        self.form_scope = FlowScope::ProjectGroup {
            group_id: created_id,
        };
        self.on_form_edited(cx);
    }

    pub(super) fn delete_project_group(&mut self, group_id: &str, cx: &mut Context<Self>) {
        let gid = group_id.to_string();
        self.mutate_project_groups(cx, move |groups| {
            groups.retain(|g| g.id != gid);
        });
        if matches!(&self.form_scope, FlowScope::ProjectGroup { group_id: cur } if cur == group_id)
        {
            self.form_scope = FlowScope::Global;
            self.on_form_edited(cx);
        }
    }

    pub(super) fn add_project_to_group(
        &mut self,
        group_id: &str,
        raw_path: &str,
        cx: &mut Context<Self>,
    ) {
        let trimmed = raw_path.trim();
        if trimmed.is_empty() {
            return;
        }
        let path = if let Some(rest) = trimmed.strip_prefix("~/")
            && let Some(home) = flux_platform::paths::home()
        {
            home.join(rest)
        } else {
            PathBuf::from(trimmed)
        };
        if !path.is_dir() {
            self.show_notice(tr("Folder does not exist"), true, cx);
            return;
        }
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| trimmed.to_string());
        let base_pid: String = name
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() {
                    c.to_ascii_lowercase()
                } else {
                    '-'
                }
            })
            .collect::<String>()
            .trim_matches('-')
            .to_string();
        let gid = group_id.to_string();
        self.mutate_project_groups(cx, move |groups| {
            if let Some(group) = groups.iter_mut().find(|g| g.id == gid) {
                if group.projects.iter().any(|p| p.path == path) {
                    return;
                }
                let base = if base_pid.is_empty() {
                    "repo".to_string()
                } else {
                    base_pid
                };
                let mut pid = base.clone();
                let mut n = 2usize;
                while group.projects.iter().any(|p| p.id == pid) {
                    pid = format!("{base}-{n}");
                    n += 1;
                }
                if group.default_project.is_none() {
                    group.default_project = Some(pid.clone());
                }
                group.projects.push(ProjectEntry {
                    id: pid,
                    name,
                    path,
                });
            }
        });
        self.group_project_path_input
            .update(cx, |i, cx| i.set_text("", cx));
    }

    pub(super) fn remove_project_from_group(
        &mut self,
        group_id: &str,
        project_id: &str,
        cx: &mut Context<Self>,
    ) {
        let gid = group_id.to_string();
        let pid = project_id.to_string();
        self.mutate_project_groups(cx, move |groups| {
            if let Some(group) = groups.iter_mut().find(|g| g.id == gid) {
                group.projects.retain(|p| p.id != pid);
                group.rules.retain(|r| r.project_id != pid);
                if group.default_project.as_deref() == Some(pid.as_str()) {
                    group.default_project = group.projects.first().map(|p| p.id.clone());
                }
            }
        });
    }

    pub(super) fn set_group_default_project(
        &mut self,
        group_id: &str,
        project_id: &str,
        cx: &mut Context<Self>,
    ) {
        let gid = group_id.to_string();
        let pid = project_id.to_string();
        self.mutate_project_groups(cx, move |groups| {
            if let Some(group) = groups.iter_mut().find(|g| g.id == gid) {
                group.default_project = Some(pid);
            }
        });
    }

    pub(super) fn add_rule_to_group(&mut self, group_id: &str, cx: &mut Context<Self>) {
        let field = self
            .group_rule_field_input
            .read(cx)
            .text()
            .trim()
            .to_string();
        let equals = self
            .group_rule_equals_input
            .read(cx)
            .text()
            .trim()
            .to_string();
        if field.is_empty() || equals.is_empty() {
            return;
        }
        let target = self.group_rule_target_project.clone();
        let gid = group_id.to_string();
        self.mutate_project_groups(cx, move |groups| {
            if let Some(group) = groups.iter_mut().find(|g| g.id == gid) {
                let project_id = target
                    .filter(|t| group.projects.iter().any(|p| &p.id == t))
                    .or_else(|| group.projects.first().map(|p| p.id.clone()));
                if let Some(project_id) = project_id {
                    group.rules.push(ProjectRouteRule {
                        field,
                        equals,
                        project_id,
                    });
                }
            }
        });
        self.group_rule_equals_input
            .update(cx, |i, cx| i.set_text("", cx));
    }

    pub(super) fn remove_rule_from_group(
        &mut self,
        group_id: &str,
        idx: usize,
        cx: &mut Context<Self>,
    ) {
        let gid = group_id.to_string();
        self.mutate_project_groups(cx, move |groups| {
            if let Some(group) = groups.iter_mut().find(|g| g.id == gid)
                && idx < group.rules.len()
            {
                group.rules.remove(idx);
            }
        });
    }

    pub(super) fn on_form_edited(&mut self, cx: &mut Context<Self>) {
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

    fn build_updated_flow(&self, base: &Flow, cx: &App) -> Flow {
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
                        .filter(|model| specific || crate::flows::models::is_model_class(model));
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

    pub(super) fn save_current(&mut self, confirm_autonomy: bool, cx: &mut Context<Self>) {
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

    pub(super) fn create_template(&mut self, kind: TemplateKind, cx: &mut Context<Self>) {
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
        let agent_ids: Vec<String> = crate::base::agent_registry::enabled_factories(cx)
            .into_iter()
            .map(|f| f.descriptor().id.as_str().to_string())
            .collect();
        let flow = create_template_flow(kind, &existing, self.project_root.clone(), &agent_ids);
        let id = flow.id.clone();
        self.selected_flow = Some(id);
        self.loaded_flow = None;
        self.selected_node = None;
        self.reset_canvas_selection();
        self.inspector_open = false;
        self.highlighted_run = None;
        self.dirty = false;
        self.measured_heights.borrow_mut().clear();
        self.needs_fit = true;
        model.update(cx, |m, cx| m.save_flow(flow, cx));
        cx.notify();
    }

    pub(super) fn create_blank(&mut self, cx: &mut Context<Self>) {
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
        let flow = create_blank_flow(&existing, self.project_root.clone());
        let id = flow.id.clone();
        self.selected_flow = Some(id);
        self.loaded_flow = None;
        self.selected_node = None;
        self.reset_canvas_selection();
        self.inspector_open = false;
        self.highlighted_run = None;
        self.dirty = false;
        self.measured_heights.borrow_mut().clear();
        self.needs_fit = true;
        model.update(cx, |m, cx| m.save_flow(flow, cx));
        cx.notify();
    }

    pub(super) fn request_delete_selected(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(flow_id) = self.selected_flow.clone() {
            self.request_delete_flow(flow_id, window, cx);
        }
    }

    /// Turns off Full Autonomy immediately on disk without saving unrelated unsaved form edits.
    pub(super) fn revoke_full_autonomy_now(&mut self, cx: &mut Context<Self>) {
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

    pub(super) fn request_full_autonomy(&mut self, window: &mut Window, cx: &mut Context<Self>) {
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

    pub(super) fn trigger_dry_run(&mut self, cx: &mut Context<Self>) {
        if self.dirty {
            self.save_current(false, cx);
        }
        let Some(model) = self.model(cx) else {
            return;
        };
        let Some(flow_id) = self.selected_flow.clone() else {
            return;
        };
        self.highlighted_run = None;
        let sample = self.dry_run_input.read(cx).text();
        model.update(cx, |m, cx| m.run_dry_run(flow_id, sample, cx));
    }

    pub(super) fn move_agent_up(&mut self, index: usize, cx: &mut Context<Self>) {
        if index > 0 && index < self.form_agents.len() {
            self.form_agents.swap(index - 1, index);
            self.on_form_edited(cx);
        }
    }

    /// Resolves the active canvas trace: selected Pulse run > live trace > last Dry Run report.
    fn resolve_trace(&self, flow: &Flow, cx: &App) -> Option<ResolvedTrace> {
        let model = self.model(cx)?;
        let m = model.read(cx);

        if let Some(run_id) = &self.highlighted_run
            && let Some(entry) = m
                .recent_runs()
                .iter()
                .find(|r| &r.run_id == run_id && r.flow_id == flow.id)
        {
            let mut nodes = HashMap::new();
            let last_idx = entry.path.len().saturating_sub(1);
            for (idx, nid) in entry.path.iter().enumerate() {
                let dur = entry
                    .step_durations_ms
                    .iter()
                    .find(|(id, _)| id == nid)
                    .map(|(_, ms)| *ms)
                    .unwrap_or(0);
                let (state, label) =
                    if idx == last_idx && entry.status == RunStatus::WaitingApproval {
                        (
                            LiveNodeState::WaitingApproval,
                            tr("Waiting approval").to_string(),
                        )
                    } else if idx == last_idx && entry.status == RunStatus::Paused {
                        (LiveNodeState::Paused, tr("Paused").to_string())
                    } else if idx == last_idx && entry.status == RunStatus::Failed {
                        (LiveNodeState::Failed, tr("Failed").to_string())
                    } else if idx == last_idx && entry.status == RunStatus::Rejected {
                        (LiveNodeState::Rejected, tr("Rejected").to_string())
                    } else {
                        let lbl = if dur > 0 {
                            format_duration_ms(dur)
                        } else {
                            "OK".to_string()
                        };
                        (LiveNodeState::Done { duration_ms: dur }, lbl)
                    };
                nodes.insert(nid.clone(), NodeTraceBadge { state, label });
            }
            return Some(ResolvedTrace {
                run_id: Some(entry.run_id.clone()),
                is_dry_run: false,
                running: false,
                selected_agent: entry.agent_id.clone(),
                nodes,
                edges: entry.edges.iter().cloned().collect(),
            });
        }

        if let Some(live) = m.live_trace(&flow.id) {
            let mut nodes = HashMap::new();
            for (nid, st) in &live.node_states {
                let label = match st {
                    LiveNodeState::Running => tr("Running…").to_string(),
                    LiveNodeState::Done { duration_ms } => {
                        if *duration_ms > 0 {
                            format_duration_ms(*duration_ms)
                        } else {
                            "OK".to_string()
                        }
                    }
                    LiveNodeState::WaitingApproval => tr("Waiting approval").to_string(),
                    LiveNodeState::Paused => tr("Paused").to_string(),
                    LiveNodeState::Rejected => tr("Rejected").to_string(),
                    LiveNodeState::Failed => tr("Failed").to_string(),
                };
                nodes.insert(
                    nid.clone(),
                    NodeTraceBadge {
                        state: st.clone(),
                        label,
                    },
                );
            }
            return Some(ResolvedTrace {
                run_id: Some(live.run_id.clone()),
                is_dry_run: live.dry_run,
                running: live.running,
                selected_agent: live.selected_agent.clone(),
                nodes,
                edges: live.traversed_edges.clone(),
            });
        }

        if let Some(report) = m.last_dry_run(&flow.id) {
            let mut nodes = HashMap::new();
            for nid in &report.visited_nodes {
                let step = report.steps.iter().find(|s| &s.node_id == nid);
                let dur = step.map_or(0, |s| s.duration_ms);
                let is_err = step.is_some_and(|s| s.error.is_some());
                let is_paused = step
                    .is_some_and(|s| s.output.get("paused").and_then(Value::as_bool) == Some(true));
                let (state, label) = if is_err {
                    (LiveNodeState::Failed, tr("Failed").to_string())
                } else if is_paused {
                    (LiveNodeState::Paused, tr("Paused").to_string())
                } else {
                    let lbl = if dur > 0 {
                        format_duration_ms(dur)
                    } else {
                        "OK".to_string()
                    };
                    (LiveNodeState::Done { duration_ms: dur }, lbl)
                };
                nodes.insert(nid.clone(), NodeTraceBadge { state, label });
            }
            return Some(ResolvedTrace {
                run_id: Some(report.run_id.clone()),
                is_dry_run: true,
                running: false,
                selected_agent: report.selected_agent.clone(),
                nodes,
                edges: report.traversed_edges.iter().cloned().collect(),
            });
        }

        None
    }

    fn render_canvas_notice(
        &self,
        metrics: OverlayMetrics,
        style: UiStyle,
        ui: UiColors,
    ) -> Option<AnyElement> {
        let notice = self.canvas_notice.as_ref()?;
        let tone = if notice.is_error {
            ui.error
        } else {
            ui.accent_text
        };
        Some(
            motion::inert(
                div()
                    .absolute()
                    .top(px(if style == UiStyle::Flat { 52.0 } else { 58.0 }))
                    .left(px(metrics.pulse_left() + 8.0))
                    .right(px(metrics.notice_right()))
                    .flex()
                    .justify_center()
                    .child(
                        div()
                            .px_3()
                            .py_1p5()
                            .rounded(px(ui::RADIUS_MD))
                            .bg(canvas_view::mix_opaque(ui.elevated, tone, 0.16))
                            .border_1()
                            .border_color(UiColors::tint(tone, 0.48))
                            .shadow(ui::island_shadow(ui))
                            .flex()
                            .items_center()
                            .gap_2()
                            .text_size(px(theme::TEXT_XS))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(tone)
                            .child(
                                icon(
                                    if notice.is_error {
                                        IconName::Warning
                                    } else {
                                        IconName::Check
                                    },
                                    tone,
                                )
                                .size(px(12.)),
                            )
                            .child(notice.text.clone()),
                    ),
            )
            .into_any_element(),
        )
    }
}

impl Render for FlowsView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ui = Theme::ui(cx);
        if self.needs_canvas_focus {
            self.needs_canvas_focus = false;
            window.focus(&self.focus_handle);
        }
        let style = ui::style(cx);
        let flow = self.current_flow(cx);
        let kill_switch = self
            .model(cx)
            .is_some_and(|m| m.read(cx).snapshot().kill_switch);

        let measured_vp = self.viewport_bounds.get();
        let has_measured_vp =
            f32::from(measured_vp.size.width) > 1.0 && f32::from(measured_vp.size.height) > 1.0;
        let win_sz = window.viewport_size();
        let vw = if has_measured_vp {
            f32::from(measured_vp.size.width)
        } else {
            (f32::from(win_sz.width) - 54.0).max(320.0)
        };
        let vh = if has_measured_vp {
            f32::from(measured_vp.size.height)
        } else {
            (f32::from(win_sz.height) - 76.0).max(240.0)
        };

        if vh < 440.0 && self.right_panel_open() && self.pulse_open {
            self.pulse_open = false;
        }

        let left_t = self.left_glide.sample(self.left_menu_open, window);
        let pulse_t = self.pulse_glide.sample(self.pulse_open, window);
        let inspector_t = self.inspector_glide.sample(self.inspector_open, window);
        if !self.inspector_open && inspector_t <= 0.001 {
            self.leaving_inspector_node = None;
        }
        self.prune_builder_chats(cx);
        let builder_t = self.builder_glide.sample(self.builder_visible(), window);

        // The right slot holds the Inspector or the builder chat: the canvas, the dock and the
        // notices make room for whichever is there.
        let mut metrics = OverlayMetrics::compute(
            vw,
            vh,
            style,
            self.left_menu_open,
            self.pulse_open,
            self.right_panel_open(),
            left_t,
            pulse_t,
            inspector_t.max(builder_t),
        );
        if self.builder_visible() {
            metrics.inspector_w = builder_panel_width(vw);
        }
        let inspector_metrics = OverlayMetrics {
            inspector_open: self.inspector_open,
            inspector_t,
            inspector_w: (vw * 0.42).clamp(248.0, 328.0),
            ..metrics
        };

        if self.needs_fit
            && let Some(flow_ref) = flow.as_ref()
        {
            let agent_count = agent_registry::enabled_factories(cx).len().max(1);
            let content =
                flow_content_bounds(flow_ref, &self.measured_heights.borrow(), agent_count);
            self.camera
                .fit_bounds(content, vw, vh, metrics.canvas_fit_insets());
            if has_measured_vp {
                self.needs_fit = false;
            }
        }

        let trace = flow.as_ref().and_then(|f| self.resolve_trace(f, cx));
        let has_trace = trace
            .as_ref()
            .is_some_and(|t| !t.nodes.is_empty() || !t.edges.is_empty());

        let want_pulse = trace.as_ref().is_some_and(|t| t.running) && motion::enabled();
        if want_pulse {
            if self.pulse_ticker.is_none() {
                self.pulse_ticker = Some(cx.spawn(async move |this, cx| {
                    loop {
                        cx.background_executor()
                            .timer(Duration::from_millis(33))
                            .await;
                        let keep_going = this
                            .update(cx, |this, cx| {
                                this.pulse_phase = (this.pulse_phase + 33.0 / 850.0).fract();
                                cx.notify();
                                true
                            })
                            .unwrap_or(false);
                        if !keep_going {
                            break;
                        }
                    }
                }));
            }
        } else if self.pulse_ticker.is_some() {
            self.pulse_ticker = None;
            self.pulse_phase = 0.0;
        }

        div()
            .id("flows-view")
            .key_context(if self.picker_open
                || self.target_picker.is_some()
                || (self.builder_visible()
                    && self.step_chat.is_none()
                    && self.visible_builder().is_none())
            {
                "FlowsPicker"
            } else {
                "FlowsCanvas"
            })
            .track_focus(&self.focus_handle)
            .on_action(cx.listener(|this, _: &Undo, window, cx| {
                if !this.is_any_text_input_focused(window, cx) {
                    this.undo(cx);
                }
            }))
            .on_action(cx.listener(|this, _: &Redo, window, cx| {
                if !this.is_any_text_input_focused(window, cx) {
                    this.redo(cx);
                }
            }))
            .on_action(cx.listener(|this, _: &DeleteSelected, window, cx| {
                if this.is_any_text_input_focused(window, cx) {
                    return;
                }
                if this.selected_zone.is_some() {
                    this.ungroup(cx);
                } else if this.multi_selection.len() >= 2 {
                    this.delete_selected_nodes(cx);
                } else if let Some(nid) = this.selected_node.clone() {
                    this.delete_node_by_id(nid, cx);
                }
            }))
            .map(|root| Self::list_actions(root, cx))
            .map(|root| Self::group_actions(root, cx))
            .on_action(cx.listener(|this, _: &DuplicateSelected, window, cx| {
                if !this.is_any_text_input_focused(window, cx)
                    && let Some(nid) = this.selected_node.clone()
                {
                    this.duplicate_node_by_id(nid, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &Cancel, window, cx| {
                if this.target_picker.is_some() {
                    this.close_target_picker(window, cx);
                } else if this.step_chat.is_some() {
                    this.close_step_chat(window, cx);
                } else if this.builder_visible() {
                    this.close_ai_builder(window, cx);
                } else if this.picker_open {
                    this.close_block_picker(window, cx);
                } else if this.interaction.is_some() {
                    this.interaction = None;
                    cx.notify();
                } else if this.clear_canvas_selection(cx) {
                    window.focus(&this.focus_handle);
                } else if this.inspector_open {
                    this.close_inspector_commit(cx);
                    window.focus(&this.focus_handle);
                }
            }))
            .on_action(cx.listener(|this, _: &PickerUp, _, cx| {
                if this.target_picker.is_some() {
                    this.target_picker_step(false, cx);
                } else if this.picker_open {
                    this.picker_selected = this.picker_selected.saturating_sub(1);
                    this.picker_needs_scroll.set(true);
                    cx.notify();
                }
            }))
            .on_action(cx.listener(|this, _: &PickerDown, _, cx| {
                if this.target_picker.is_some() {
                    this.target_picker_step(true, cx);
                } else if this.picker_open {
                    let count = this.filtered_picker_ids(cx).len();
                    if count > 0 {
                        this.picker_selected = (this.picker_selected + 1).min(count - 1);
                        this.picker_needs_scroll.set(true);
                    }
                    cx.notify();
                }
            }))
            .on_action(cx.listener(|this, _: &PickerConfirm, window, cx| {
                if this.target_picker.is_some() {
                    this.target_picker_confirm(window, cx);
                } else if this.builder_visible() && this.step_chat.is_none() {
                    this.submit_ai_builder(window, cx);
                } else if this.picker_open {
                    this.confirm_picker_selection(cx);
                    window.focus(&this.focus_handle);
                }
            }))
            .on_mouse_move(cx.listener(Self::on_view_mouse_move))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::on_view_mouse_up))
            .on_mouse_up_out(MouseButton::Left, cx.listener(Self::on_view_mouse_up))
            .relative()
            .size_full()
            .overflow_hidden()
            .font_family(theme::UI_FONT)
            .text_size(px(theme::TEXT_MD))
            .text_color(ui.foreground)
            // Full-bleed canvas
            .child(self.render_canvas_stage(
                flow.as_ref(),
                trace.as_ref(),
                metrics,
                kill_switch,
                ui,
                cx,
            ))
            // Stop-All alert banner (or transient canvas notice when kill switch is off)
            .when(kill_switch, |root| {
                root.child(
                    div()
                        .absolute()
                        .top(px(if style == UiStyle::Flat { 52.0 } else { 58.0 }))
                        .left(px(metrics.pulse_left() + 8.0))
                        .right(px(metrics.notice_right()))
                        .flex()
                        .justify_center()
                        .child(
                            div()
                                .px_3()
                                .py_1p5()
                                .rounded(px(ui::RADIUS_MD))
                                .bg(canvas_view::mix_opaque(ui.elevated, ui.error, 0.24))
                                .border_1()
                                .border_color(UiColors::tint(ui.error, 0.55))
                                .flex()
                                .items_center()
                                .gap_2()
                                .text_size(px(theme::TEXT_XS))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(ui.error)
                                .child(icon(IconName::Warning, ui.error).size(px(13.)))
                                .child(tr(
                                    "Stop All is active: new triggers are ignored and queued runs are paused.",
                                )),
                        ),
                )
            })
            .when(!kill_switch, |root| {
                root.children(self.render_canvas_notice(metrics, style, ui))
            })
            // 1. Left floating/docked menu and/or collapsed top-left pill
            .children(self.render_left_overlay(flow.as_ref(), metrics, style, ui, cx))
            // 2. Top-right HUD
            .child(self.render_top_right_hud(flow.as_ref(), metrics, style, ui, cx))
            // 3. Bottom Pulse sheet (grounded)
            .children(self.render_pulse_sheet(has_trace, metrics, style, ui, cx))
            // 4. Floating approval toast (only when Pulse is collapsed and approval awaits)
            .children(self.render_floating_approval_toast(metrics, style, ui, cx))
            // 5. Floating bottom dock gliding above Pulse
            .child(self.render_bottom_dock(metrics, style, ui, cx))
            // 6. Slide-in Right Inspector
            .children(self.render_inspector(
                flow.as_ref(),
                trace.as_ref(),
                inspector_metrics,
                style,
                ui,
                cx,
            ))
            // 8. Centered Block Picker popover (`+ Block` or mid-wire `+`)
            .children(self.render_block_picker(metrics, ui, cx))
            // 8b. The «Choose a chat…» list of the Inspector's target fields
            .children(self.render_target_picker(metrics, ui, cx))
            // 9. Right builder chat panel (`Build with Claude / Gemini`), in the Inspector's place
            .children(self.render_builder_panel(metrics, builder_t, style, ui, cx))
            // 10. Floating drag ghost while dragging a block from the sidebar catalog
            .children(self.render_catalog_drag_ghost(ui))
            // 11. The menu of the right button over a row of «My automations»
            .child(self.render_list_menu())
    }
}

// --- Shared localization, condition, parameter, and formatting helpers ---

pub(super) fn plugin_short_name(plugin_id: &str, cx: &App) -> String {
    plugin_display_name(plugin_id, cx)
}

pub(super) fn trigger_label(trigger_id: &str) -> &'static str {
    match trigger_id {
        "mention" => tr("Mention"),
        "direct-message" => tr("Direct message"),
        "new-message" => tr("Any message"),
        "summoned" => tr("Summoned"),
        "assigned" => tr("Assigned to me"),
        "board-update" => tr("Board updated"),
        "interval" => tr("Interval"),
        "cron" => tr("Cron"),
        _ => tr("Trigger"),
    }
}

pub(super) fn port_label(port_id: &str) -> String {
    match port_id {
        "out" => tr("event").to_string(),
        "pass" => tr("pass").to_string(),
        "skip" => tr("skip").to_string(),
        "ok" => tr("quota ok").to_string(),
        "fail" => tr("failed").to_string(),
        "pause" => tr("paused").to_string(),
        "done" => tr("finished").to_string(),
        "approved" => tr("approved").to_string(),
        "rejected" => tr("rejected").to_string(),
        "code" => tr("code").to_string(),
        "chat" => tr("chat").to_string(),
        "reply" => tr("reply").to_string(),
        "ignore" => tr("ignore").to_string(),
        "answer" => tr("answer").to_string(),
        "fix" => tr("fix").to_string(),
        other if !other.trim().is_empty() => other.to_string(),
        _ => tr("next").to_string(),
    }
}

/// Node-aware port label: `"ok"` reads as "quota ok" on `QuotaRouter` and "finished" on `FluxOp`.
pub(super) fn port_label_for_node(kind: &NodeKind, port_id: &str) -> String {
    if port_id == "ok" && !matches!(kind, NodeKind::QuotaRouter(_)) {
        return tr("finished").to_string();
    }
    port_label(port_id)
}

/// Enforces security invariants during Undo/Redo: never changes the live `enabled` switch and
/// never silently resurrects `FullAutonomy` without explicit re-confirmation in the safety dialog.
/// Returns `true` if any node was downgraded back to `RequireApproval`.
fn apply_undo_security_invariants(current: &Flow, restored: &mut Flow) -> bool {
    restored.enabled = current.enabled;
    restored.full_autonomy_confirmed = current.full_autonomy_confirmed;
    restored.full_autonomy_hash = current.full_autonomy_hash.clone();
    restored.revoke_if_autonomy_invalid()
}

/// Finds a non-overlapping world position near `base` when clicking `+ Block` or a catalog item.
fn non_overlapping_spawn_position(flow: &Flow, mut pos: Pt) -> Pt {
    for _ in 0..16 {
        let collides = flow.nodes.iter().any(|n| {
            (n.position.x - pos.x).abs() < NODE_WIDTH + 16.0 && (n.position.y - pos.y).abs() < 260.0
        });
        if !collides {
            break;
        }
        pos.y += 280.0;
    }
    pos
}

/// Remaps or prunes outgoing wires from an Agent node whenever its routing branches change so no
/// dead/unreachable branch ports remain on the canvas.
fn reconcile_agent_branch_edges(
    flow: &mut Flow,
    node_id: &NodeId,
    old_branches: &[String],
    old_default: &str,
    new_branches: &[String],
    new_default: &str,
) {
    let valid_ports: HashSet<String> = if new_branches.is_empty() {
        ["done".to_string()].into_iter().collect()
    } else {
        let mut s: HashSet<String> = new_branches.iter().cloned().collect();
        if !new_default.is_empty() {
            s.insert(new_default.to_string());
        }
        s
    };

    if old_branches.is_empty() && !new_branches.is_empty() && !new_default.is_empty() {
        for edge in &mut flow.edges {
            if &edge.from == node_id && edge.from_port == "done" {
                edge.from_port = new_default.to_string();
            }
        }
    } else if !old_branches.is_empty() && new_branches.is_empty() {
        for edge in &mut flow.edges {
            if &edge.from == node_id && edge.from_port == old_default {
                edge.from_port = "done".to_string();
            }
        }
    }

    let mut seen_out: HashSet<(String, NodeId)> = HashSet::new();
    flow.edges.retain(|edge| {
        if &edge.from != node_id {
            return true;
        }
        valid_ports.contains(&edge.from_port)
            && seen_out.insert((edge.from_port.clone(), edge.to.clone()))
    });
}

pub(super) fn run_status_label(status: &RunStatus) -> &'static str {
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

pub(super) fn format_duration_ms(ms: u64) -> String {
    if ms < 1000 {
        trf("{0} ms", &[&ms.to_string()])
    } else if ms < 60_000 {
        let secs = ms as f64 / 1000.0;
        trf("{0} s", &[&format!("{secs:.1}")])
    } else {
        let mins = ms / 60_000;
        let rem_secs = (ms % 60_000) / 1000;
        trf("{0} m {1} s", &[&mins.to_string(), &rem_secs.to_string()])
    }
}

fn split_csv(text: &str) -> Vec<String> {
    text.split(',')
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect()
}

fn apply_reserve_override(agents: &mut [AgentCandidate], current_text: &str, initial_text: &str) {
    if current_text.trim() == initial_text.trim() {
        return;
    }
    let reserve_5h = current_text.trim().parse::<u8>().unwrap_or(25).min(95);
    for cand in agents {
        cand.reserve_5h_pct = reserve_5h;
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

pub(super) fn has_invalid_quiet_hours(start: &str, end: &str) -> bool {
    let s = start.trim();
    let e = end.trim();
    if s.is_empty() && e.is_empty() {
        return false;
    }
    parse_quiet_hours(s, e).is_none()
}

pub(super) fn format_param_value(val: &Value) -> String {
    match val {
        Value::Null => String::new(),
        Value::String(s) => s.clone(),
        Value::Bool(b) => b.to_string(),
        Value::Number(n) => n.to_string(),
        other => serde_json::to_string(other).unwrap_or_default(),
    }
}

fn parse_param_value(raw: &str, kind: SchemaValueKind) -> Value {
    let trimmed = raw.trim();
    // Preserve template placeholders verbatim even for integer/boolean schema fields.
    if trimmed.contains("{{") && trimmed.contains("}}") {
        return Value::String(raw.to_string());
    }
    match kind {
        SchemaValueKind::String => Value::String(raw.to_string()),
        SchemaValueKind::Integer => trimmed
            .parse::<i64>()
            .map(Value::from)
            .unwrap_or_else(|_| Value::String(raw.to_string())),
        SchemaValueKind::Number => trimmed
            .parse::<f64>()
            .ok()
            .and_then(serde_json::Number::from_f64)
            .map(Value::Number)
            .unwrap_or_else(|| Value::String(raw.to_string())),
        SchemaValueKind::Boolean => match trimmed.to_ascii_lowercase().as_str() {
            "true" | "1" | "yes" => Value::Bool(true),
            "false" | "0" | "no" => Value::Bool(false),
            _ => Value::String(raw.to_string()),
        },
        SchemaValueKind::Json => {
            serde_json::from_str(trimmed).unwrap_or_else(|_| Value::String(raw.to_string()))
        }
    }
}

pub(super) fn collect_params_json(params: &[ParamEditorField], cx: &App) -> Value {
    let mut map = Map::new();
    for param in params {
        let raw = param.input.read(cx).text();
        if raw == param.initial_text
            && let Some(orig) = &param.original
        {
            map.insert(param.name.clone(), orig.clone());
            continue;
        }
        if raw.trim().is_empty() && !param.required {
            continue;
        }
        map.insert(param.name.clone(), parse_param_value(&raw, param.kind));
    }
    Value::Object(map)
}

fn parse_scalar_condition_value(raw: &str) -> Value {
    let trimmed = raw.trim();
    if trimmed.eq_ignore_ascii_case("true") {
        return Value::Bool(true);
    }
    if trimmed.eq_ignore_ascii_case("false") {
        return Value::Bool(false);
    }
    if let Ok(i) = trimmed.parse::<i64>() {
        return Value::from(i);
    }
    Value::String(trimmed.to_string())
}

fn format_condition_value(val: &Value) -> String {
    match val {
        Value::String(s) => s.clone(),
        Value::Bool(b) => b.to_string(),
        Value::Number(n) => n.to_string(),
        other => other.to_string(),
    }
}

fn parse_single_leaf_condition(cond: &Condition) -> Option<(String, ConditionOpChoice, String)> {
    match cond {
        Condition::Contains { field, substring } => Some((
            field.clone(),
            ConditionOpChoice::Contains,
            substring.clone(),
        )),
        Condition::Equals { field, value } => Some((
            field.clone(),
            ConditionOpChoice::Equals,
            format_condition_value(value),
        )),
        Condition::NotEquals { field, value } => Some((
            field.clone(),
            ConditionOpChoice::NotEquals,
            format_condition_value(value),
        )),
        Condition::In { field, values } => {
            let formatted: Vec<String> = values.iter().map(format_condition_value).collect();
            // Values containing commas cannot round-trip losslessly through CSV editing.
            if formatted.iter().any(|s| s.contains(',')) {
                return None;
            }
            Some((field.clone(), ConditionOpChoice::In, formatted.join(", ")))
        }
        Condition::Exists { field } => {
            Some((field.clone(), ConditionOpChoice::Exists, String::new()))
        }
        _ => None,
    }
}

fn parse_leaf_conditions(
    conditions: &[Condition],
) -> Option<Vec<(String, ConditionOpChoice, String)>> {
    let mut out = Vec::with_capacity(conditions.len());
    for c in conditions {
        out.push(parse_single_leaf_condition(c)?);
    }
    Some(out)
}

fn build_leaf_condition(field: &str, op: ConditionOpChoice, raw_value: &str) -> Option<Condition> {
    let field = field.trim().to_string();
    if field.is_empty() {
        return None;
    }
    match op {
        ConditionOpChoice::Contains => Some(Condition::Contains {
            field,
            substring: raw_value.trim().to_string(),
        }),
        ConditionOpChoice::Equals => Some(Condition::Equals {
            field,
            value: parse_scalar_condition_value(raw_value),
        }),
        ConditionOpChoice::NotEquals => Some(Condition::NotEquals {
            field,
            value: parse_scalar_condition_value(raw_value),
        }),
        ConditionOpChoice::In => {
            let values: Vec<Value> = split_csv(raw_value)
                .into_iter()
                .map(|s| parse_scalar_condition_value(&s))
                .collect();
            Some(Condition::In { field, values })
        }
        ConditionOpChoice::Exists => Some(Condition::Exists { field }),
    }
}

fn build_condition_from_editors(
    mode: &ConditionCombinator,
    rules: &[ConditionRuleEditor],
    cx: &App,
) -> Option<Condition> {
    match mode {
        ConditionCombinator::None => None,
        ConditionCombinator::CustomPreserved(cond) => Some(cond.clone()),
        ConditionCombinator::All | ConditionCombinator::Any => {
            let built: Vec<Condition> = rules
                .iter()
                .filter_map(|r| {
                    let field = r.field_input.read(cx).text();
                    let val = r.value_input.read(cx).text();
                    if field == r.initial_field
                        && r.op == r.initial_op
                        && val == r.initial_value
                        && let Some(orig) = &r.original
                    {
                        return Some(orig.clone());
                    }
                    build_leaf_condition(&field, r.op, &val)
                })
                .collect();
            match built.len() {
                0 => None,
                1 => built.into_iter().next(),
                _ => match mode {
                    ConditionCombinator::All => Some(Condition::All { conditions: built }),
                    ConditionCombinator::Any => Some(Condition::Any { conditions: built }),
                    _ => None,
                },
            }
        }
    }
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

    #[test]
    fn overlay_metrics_flat_has_zero_margin_and_islands_floats() {
        let islands = OverlayMetrics::compute(
            1280.0,
            800.0,
            UiStyle::Islands,
            true,
            true,
            true,
            1.0,
            1.0,
            1.0,
        );
        assert_eq!(islands.margin, 12.0);
        assert!(islands.pulse_left() > islands.left_w);

        let flat = OverlayMetrics::compute(
            1280.0,
            800.0,
            UiStyle::Flat,
            true,
            true,
            true,
            1.0,
            1.0,
            1.0,
        );
        assert_eq!(flat.margin, 0.0);
        assert_eq!(flat.pulse_left(), flat.left_w);
    }

    #[test]
    fn unchanged_reserve_preserves_distinct_per_agent_reserves() {
        let mut agents = crate::flows::templates::default_candidates(&[]);
        assert_eq!(agents[0].reserve_5h_pct, 25);
        assert_eq!(agents[1].reserve_5h_pct, 20);

        apply_reserve_override(&mut agents, "25", "25");
        assert_eq!(agents[0].reserve_5h_pct, 25);
        assert_eq!(agents[1].reserve_5h_pct, 20);

        apply_reserve_override(&mut agents, "30", "25");
        assert_eq!(agents[0].reserve_5h_pct, 30);
        assert_eq!(agents[1].reserve_5h_pct, 30);

        apply_reserve_override(&mut agents, "120", "25");
        assert_eq!(agents[0].reserve_5h_pct, 95);
    }

    #[test]
    fn condition_leaf_round_trips_and_coerces_scalars() {
        let eq = build_leaf_condition("trigger.is_dm", ConditionOpChoice::Equals, "true").unwrap();
        assert_eq!(
            eq,
            Condition::Equals {
                field: "trigger.is_dm".into(),
                value: Value::Bool(true),
            }
        );
        let parsed = parse_single_leaf_condition(&eq).unwrap();
        assert_eq!(parsed.0, "trigger.is_dm");
        assert_eq!(parsed.1, ConditionOpChoice::Equals);
        assert_eq!(parsed.2, "true");

        let in_list =
            build_leaf_condition("trigger.queue", ConditionOpChoice::In, "FLUX, BE").unwrap();
        assert_eq!(
            in_list,
            Condition::In {
                field: "trigger.queue".into(),
                values: vec![Value::String("FLUX".into()), Value::String("BE".into())],
            }
        );
    }

    #[test]
    fn param_value_preserves_template_placeholders_on_numeric_fields() {
        assert_eq!(
            parse_param_value("42", SchemaValueKind::Integer),
            Value::from(42)
        );
        assert_eq!(
            parse_param_value("{{trigger.limit}}", SchemaValueKind::Integer),
            Value::String("{{trigger.limit}}".into())
        );
        assert_eq!(
            parse_param_value("true", SchemaValueKind::Boolean),
            Value::Bool(true)
        );
    }

    #[test]
    fn port_label_preserves_custom_router_branch_names() {
        assert_eq!(port_label("urgent"), "urgent");
        assert_eq!(port_label("escalate_l2"), "escalate_l2");
    }

    #[test]
    fn port_label_for_node_distinguishes_quota_ok_from_flux_op_ok() {
        let quota = NodeKind::QuotaRouter(flux_flow::QuotaRouterConfig {
            agents: Vec::new(),
            work_kind: flux_flow::WorkKind::Chat,
            requires_worktree: false,
            keep_awake: false,
            pause_policy: None,
            ok_port: "ok".into(),
            routes: Vec::new(),
        });
        let notify = NodeKind::FluxOp(FluxOpConfig::Notify {
            title_template: String::new(),
            body_template: String::new(),
            also_remote: true,
        });
        assert_eq!(port_label_for_node(&quota, "ok"), tr("quota ok"));
        assert_eq!(port_label_for_node(&notify, "ok"), tr("finished"));
    }

    #[test]
    fn undo_preserves_enabled_and_never_resurrects_autonomy() {
        let mut current = crate::flows::templates::create_template_flow(
            TemplateKind::TelegramResponder,
            &[],
            None,
            &[],
        );
        let mut past_snapshot = current.clone();
        past_snapshot.enabled = true;
        for node in &mut past_snapshot.nodes {
            if let NodeKind::Approval(cfg) = &mut node.kind {
                cfg.mode = ApprovalMode::FullAutonomy;
            }
        }
        past_snapshot.confirm_full_autonomy();

        // Current flow has been disabled and autonomy revoked: Undo must NEVER undo either!
        current.enabled = false;
        current.revoke_full_autonomy();

        let downgraded = apply_undo_security_invariants(&current, &mut past_snapshot);
        assert!(downgraded);
        assert!(!past_snapshot.enabled);
        assert!(!past_snapshot.full_autonomy_confirmed);
        assert!(past_snapshot.nodes.iter().all(|n| match &n.kind {
            NodeKind::Approval(cfg) => cfg.mode == ApprovalMode::RequireApproval,
            NodeKind::PluginAction(cfg) => cfg.approval == ApprovalMode::RequireApproval,
            _ => true,
        }));
    }

    #[test]
    fn reconcile_agent_branch_edges_remaps_and_prunes_dead_wires() {
        let mut flow = crate::flows::templates::create_template_flow(
            TemplateKind::TelegramResponder,
            &[],
            None,
            &[],
        );
        let agent_id = NodeId::from("agent");
        let approval_id = NodeId::from("approval");
        // Switching from unbranched ("done") to ["reply", "ignore"] (default "reply") remaps "done".
        reconcile_agent_branch_edges(
            &mut flow,
            &agent_id,
            &[],
            "done",
            &["reply".into(), "ignore".into()],
            "reply",
        );
        assert!(
            flow.edges
                .iter()
                .any(|e| { e.from == agent_id && e.from_port == "reply" && e.to == approval_id })
        );
        assert!(
            !flow
                .edges
                .iter()
                .any(|e| e.from == agent_id && e.from_port == "done")
        );

        // Removing "reply" prunes the dead edge leaving zero unreachable wires.
        reconcile_agent_branch_edges(
            &mut flow,
            &agent_id,
            &["reply".into(), "ignore".into()],
            "reply",
            &["ignore".into()],
            "ignore",
        );
        assert!(
            !flow
                .edges
                .iter()
                .any(|e| e.from == agent_id && e.from_port == "reply")
        );
    }

    #[test]
    fn non_overlapping_spawn_position_nudges_away_from_existing_sibling() {
        let flow = crate::flows::templates::create_template_flow(
            TemplateKind::TelegramResponder,
            &[],
            None,
            &[],
        );
        let existing = flow.nodes[1].position;
        let placed = non_overlapping_spawn_position(&flow, Pt::new(existing.x, existing.y));
        assert!((placed.y - existing.y).abs() >= 180.0);
    }

    #[test]
    fn condition_in_with_commas_falls_back_to_custom_preserved() {
        let cond = Condition::In {
            field: "trigger.title".into(),
            values: vec![Value::String("a, b".into()), Value::String("c".into())],
        };
        assert!(parse_single_leaf_condition(&cond).is_none());
    }
}
