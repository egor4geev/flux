//! Full-bleed visual Automations workspace on GPUI (ADR-045, Part 3a — Canvas Viewing).
//!
//! Composition matching the approved design spec (`zen-studio.html`, `Design System.md`):
//! - Full-bleed interactive node canvas (`canvas_view.rs`, `geometry.rs`) with pan/zoom/pinch,
//!   dot grid, semantic dashed zones, gradient cubic Bezier wires, and semantic node cards.
//! - Left floating glass menu (or flush 0 px docked panel in Flat style) with
//!   `[Automations | Blocks]` tabs, 5-hour agent quota bars, and collapse-to-pill (`overlays.rs`).
//! - Top-right HUD with compact quotas, flow status/switch, Dry Run, flow settings, and Stop All.
//! - Right slide-in Inspector (`inspector.rs`) with Settings (per-node fields, `{{variable}}`
//!   chips, "With approval ↔ Full autonomy" trust toggle) and Data (live/dry-run step I/O JSON).
//! - Grounded bottom Pulse ("Пульт") with path-highlighting Runs, Approvals, and Queue & Digest,
//!   plus a floating dock gliding above it (`-`, `100%`, `+`, `Fit`, `Pulse`).

mod canvas_view;
mod geometry;
mod inspector;
mod overlays;

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::rc::Rc;
#[cfg(feature = "scenario")]
use std::time::SystemTime;
use std::time::{Duration, Instant};

use flux_flow::model::DEFAULT_STALE_AFTER_SECS;
use flux_flow::{
    AgentCandidate, AgentSelection, ApprovalMode, ApprovalResolution, EdgeId, Flow, FlowId, NodeId,
    NodeKind, PausePolicy, QuietHours, RunId, RunStatus, SandboxProfile,
};
use gpui::{
    App, AppContext as _, Bounds, Context, Entity, FocusHandle, Focusable, FontWeight, IntoElement,
    KeyBinding, Pixels, Point, Render, Subscription, Task, Window, actions, div, prelude::*, px,
};

use self::geometry::{
    CanvasCamera, Pt, Rect, ViewportInsets, WireCubic, ZOOM_STEP, flow_content_bounds,
};
use crate::claude::LatestLimits;
use crate::dialog::Dialog;
use crate::flow_service::{self, FlowsModel, LiveNodeState};
use crate::flow_templates::{TemplateKind, create_template_flow};
use crate::i18n::{tr, trf};
use crate::icons::{IconName, icon};
use crate::input::{InputEvent, TextInput};
use crate::motion;
use crate::prompt_input::{PromptInput, PromptInputEvent};
use crate::settings::UiStyle;
use crate::theme::{self, Theme, UiColors};
use crate::ui;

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

/// Active canvas pan drag gesture state.
#[derive(Debug, Clone, Copy)]
pub(super) struct PanDrag {
    pub start_window: Point<Pixels>,
    pub orig_pan_x: f32,
    pub orig_pan_y: f32,
    pub moved: bool,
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
    fn compute(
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
        let inspector_w = (viewport_w * 0.42).clamp(248.0, 322.0);
        let pulse_h = (viewport_h * 0.34).clamp(136.0, 212.0);
        Self {
            viewport_w,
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

    fn canvas_fit_insets(self) -> ViewportInsets {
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

/// Per-window Automations UI observing the app-wide [`FlowsModel`].
pub struct FlowsView {
    focus_handle: FocusHandle,
    project_root: Option<PathBuf>,
    selected_flow: Option<FlowId>,
    loaded_flow: Option<FlowId>,
    selected_node: Option<NodeId>,
    loading_form: bool,
    dirty: bool,
    autonomy_revoked_notice: bool,
    // Canvas camera, hit cache, and measured node heights.
    camera: CanvasCamera,
    needs_fit: bool,
    pan_drag: Option<PanDrag>,
    hovered_edge: Option<EdgeId>,
    viewport_bounds: Rc<Cell<Bounds<Pixels>>>,
    measured_heights: Rc<RefCell<HashMap<NodeId, f32>>>,
    wire_hit_cache: Rc<RefCell<Vec<(EdgeId, WireCubic)>>>,
    node_hit_rects: Rc<RefCell<Vec<Rect>>>,
    pulse_phase: f32,
    pulse_ticker: Option<Task<()>>,
    // Overlay states and smooth open/collapse glides.
    left_menu_open: bool,
    left_tab: LeftTab,
    inspector_open: bool,
    inspector_tab: InspectorTab,
    leaving_inspector_node: Option<NodeId>,
    pulse_open: bool,
    pulse_tab: PulseTab,
    pulse_right_view: PulseRightView,
    left_glide: PanelGlide,
    pulse_glide: PanelGlide,
    inspector_glide: PanelGlide,
    highlighted_run: Option<RunId>,
    // Form inputs (shared between Node Inspector and Flow Settings).
    name_input: Entity<TextInput>,
    node_title_input: Entity<TextInput>,
    blocks_search_input: Entity<TextInput>,
    prompt_input: Entity<PromptInput>,
    cooldown_input: Entity<TextInput>,
    streak_input: Entity<TextInput>,
    allow_targets_input: Entity<TextInput>,
    quiet_start_input: Entity<TextInput>,
    quiet_end_input: Entity<TextInput>,
    reserve_5h_input: Entity<TextInput>,
    dry_run_input: Entity<TextInput>,
    // Structured non-text form state (scoped to specific node ids for multi-node flows).
    pending_node_titles: HashMap<NodeId, String>,
    form_trigger_node: Option<NodeId>,
    form_guard_node: Option<NodeId>,
    form_quota_node: Option<NodeId>,
    form_agent_node: Option<NodeId>,
    form_trigger_plugin: String,
    form_trigger_id: String,
    form_filter_self: bool,
    form_pause_policy: PausePolicyChoice,
    form_keep_awake: bool,
    form_agents: Vec<AgentCandidate>,
    form_reserve_5h_initial: String,
    form_agent_selection: AgentSelection,
    form_sandbox: SandboxProfile,
    form_approval_mode: ApprovalMode,
    // Inline draft editors per pending approval id + their normalized initial text.
    draft_edits: HashMap<String, Entity<TextInput>>,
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
        let blocks_search_input = cx.new(|cx| TextInput::new(tr("Search blocks…"), cx));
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
            cx.subscribe(&node_title_input, |this, input, _: &InputEvent, cx| {
                if this.loading_form {
                    return;
                }
                if let Some(nid) = this.selected_node.clone() {
                    let title = input.read(cx).text();
                    let unchanged = this
                        .current_flow(cx)
                        .and_then(|f| f.node(&nid).map(|n| n.title == title))
                        .unwrap_or(false);
                    if unchanged {
                        this.pending_node_titles.remove(&nid);
                    } else {
                        this.pending_node_titles.insert(nid, title);
                    }
                }
                this.on_form_edited(cx);
            }),
        );
        subs.push(
            cx.subscribe(&blocks_search_input, |_, _, _: &InputEvent, cx| {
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
        if let Some(region) = crate::region_guard::global(cx) {
            subs.push(cx.observe(&region, |_, _, cx| cx.notify()));
        }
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
            selected_node: None,
            loading_form: false,
            dirty: false,
            autonomy_revoked_notice: false,
            camera: CanvasCamera::default(),
            needs_fit: true,
            pan_drag: None,
            hovered_edge: None,
            viewport_bounds: Rc::new(Cell::new(Bounds::default())),
            measured_heights: Rc::new(RefCell::new(HashMap::new())),
            wire_hit_cache: Rc::new(RefCell::new(Vec::new())),
            node_hit_rects: Rc::new(RefCell::new(Vec::new())),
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
            name_input,
            node_title_input,
            blocks_search_input,
            prompt_input,
            cooldown_input,
            streak_input,
            allow_targets_input,
            quiet_start_input,
            quiet_end_input,
            reserve_5h_input,
            dry_run_input,
            pending_node_titles: HashMap::new(),
            form_trigger_node: None,
            form_guard_node: None,
            form_quota_node: None,
            form_agent_node: None,
            form_trigger_plugin: String::new(),
            form_trigger_id: String::new(),
            form_filter_self: true,
            form_pause_policy: PausePolicyChoice::QueueAndRun,
            form_keep_awake: false,
            form_agents: Vec::new(),
            form_reserve_5h_initial: String::from("25"),
            form_agent_selection: AgentSelection::FromRouter,
            form_sandbox: SandboxProfile::ReadOnly,
            form_approval_mode: ApprovalMode::RequireApproval,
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

    // --- Scenario helpers ---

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
        self.selected_node = None;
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

    /// Scenario helper: selects a node on the canvas and opens the right inspector on `tab`.
    #[cfg(feature = "scenario")]
    pub fn scenario_select_node(&mut self, node_id: &str, tab: &str, cx: &mut Context<Self>) {
        self.inspector_tab = if tab == "data" {
            InspectorTab::Data
        } else {
            InspectorTab::Settings
        };
        if node_id == "none" {
            self.inspector_open = false;
            self.selected_node = None;
            cx.notify();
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

    // --- State synchronization & actions ---

    pub(super) fn model(&self, cx: &App) -> Option<Entity<FlowsModel>> {
        flow_service::global(cx)
    }

    fn current_flow(&self, cx: &App) -> Option<Flow> {
        let selected = self.selected_flow.as_ref()?;
        self.model(cx)?
            .read(cx)
            .snapshot()
            .flows
            .iter()
            .find(|f| &f.id == selected)
            .cloned()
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
            self.load_flow_into_form(flow, cx);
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
                // Record the normalized single-line text so sending an untouched multi-line draft
                // uses `ApprovalResolution::Approve` and preserves line breaks verbatim.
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
        self.selected_flow = Some(id.clone());
        self.loaded_flow = None;
        self.selected_node = None;
        self.inspector_open = false;
        self.highlighted_run = None;
        self.dirty = false;
        self.autonomy_revoked_notice = false;
        self.measured_heights.borrow_mut().clear();
        self.needs_fit = true;
        if let Some(flow) = self.current_flow(cx) {
            self.load_flow_into_form(&flow, cx);
        }
        cx.notify();
    }

    pub(super) fn select_node(&mut self, id: NodeId, open_inspector: bool, cx: &mut Context<Self>) {
        self.selected_node = Some(id.clone());
        self.leaving_inspector_node = Some(id.clone());
        if open_inspector {
            self.inspector_open = true;
            // On compact viewports (e.g. 200% scale 604×400), keep canvas + inspector spacious.
            let vp = self.viewport_bounds.get();
            if f32::from(vp.size.height) > 1.0 && f32::from(vp.size.height) < 460.0 {
                self.pulse_open = false;
            }
            if f32::from(vp.size.width) > 1.0 && f32::from(vp.size.width) < 700.0 {
                self.left_menu_open = false;
            }
        }
        let title = self
            .pending_node_titles
            .get(&id)
            .cloned()
            .or_else(|| {
                self.current_flow(cx)
                    .and_then(|f| f.node(&id).map(|n| n.title.clone()))
            })
            .unwrap_or_default();
        self.loading_form = true;
        self.node_title_input
            .update(cx, |input, cx| input.set_text(&title, cx));
        self.loading_form = false;
        cx.notify();
    }

    pub(super) fn open_flow_settings(&mut self, cx: &mut Context<Self>) {
        self.selected_node = None;
        self.leaving_inspector_node = None;
        self.inspector_open = true;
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
        if self.selected_flow.as_ref() != Some(&flow_id) {
            self.select_flow(flow_id, cx);
        }
        if self.highlighted_run.as_ref() == Some(&run_id) {
            self.highlighted_run = None;
        } else {
            self.highlighted_run = Some(run_id);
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

    pub(super) fn zoom_step(&mut self, zoom_in: bool, cx: &mut Context<Self>) {
        let vp = self.viewport_bounds.get();
        let center = Pt::new(
            f32::from(vp.size.width).max(600.0) * 0.5,
            f32::from(vp.size.height).max(400.0) * 0.5,
        );
        let next = if zoom_in {
            self.camera.zoom * ZOOM_STEP
        } else {
            self.camera.zoom / ZOOM_STEP
        };
        self.camera.zoom_around(center, next);
        cx.notify();
    }

    pub(super) fn reset_zoom_100(&mut self, cx: &mut Context<Self>) {
        let vp = self.viewport_bounds.get();
        let center = Pt::new(
            f32::from(vp.size.width).max(600.0) * 0.5,
            f32::from(vp.size.height).max(400.0) * 0.5,
        );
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
        let metrics = OverlayMetrics::compute(
            vw,
            vh,
            style,
            self.left_menu_open,
            self.pulse_open,
            self.inspector_open,
            if self.left_menu_open { 1.0 } else { 0.0 },
            if self.pulse_open { 1.0 } else { 0.0 },
            if self.inspector_open { 1.0 } else { 0.0 },
        );
        let agent_count = crate::agent_registry::enabled_factories(cx).len().max(1);
        let bounds = flow_content_bounds(&flow, &self.measured_heights.borrow(), agent_count);
        self.camera
            .fit_bounds(bounds, vw, vh, metrics.canvas_fit_insets());
        self.needs_fit = false;
        cx.notify();
    }

    fn load_flow_into_form(&mut self, flow: &Flow, cx: &mut Context<Self>) {
        self.loading_form = true;
        self.loaded_flow = Some(flow.id.clone());
        self.autonomy_revoked_notice = false;
        self.pending_node_titles.clear();
        self.name_input
            .update(cx, |input, cx| input.set_text(&flow.name, cx));

        let mut prompt = String::new();
        let mut cooldown = String::from("60");
        let mut streak = String::from("3");
        let mut allow_targets = String::new();
        let mut quiet_start = String::new();
        let mut quiet_end = String::new();
        let mut reserve_5h = String::from("25");
        self.form_trigger_node = None;
        self.form_guard_node = None;
        self.form_quota_node = None;
        self.form_agent_node = None;
        self.form_trigger_plugin.clear();
        self.form_trigger_id.clear();
        self.form_filter_self = true;
        self.form_pause_policy = PausePolicyChoice::QueueAndRun;
        self.form_keep_awake = false;
        self.form_agents.clear();
        self.form_agent_selection = AgentSelection::FromRouter;
        self.form_sandbox = SandboxProfile::ReadOnly;
        self.form_approval_mode = ApprovalMode::RequireApproval;

        for node in &flow.nodes {
            match &node.kind {
                NodeKind::Trigger(cfg) if self.form_trigger_node.is_none() => {
                    self.form_trigger_node = Some(node.id.clone());
                    self.form_trigger_plugin = cfg.plugin_id.clone();
                    self.form_trigger_id = cfg.trigger_id.clone();
                    self.form_filter_self = cfg.filter_self;
                    self.form_pause_policy = PausePolicyChoice::from_policy(cfg.pause_policy);
                }
                NodeKind::Guard(cfg) if self.form_guard_node.is_none() => {
                    self.form_guard_node = Some(node.id.clone());
                    cooldown = cfg.cooldown_secs.to_string();
                    streak = cfg.max_streak.to_string();
                    allow_targets = cfg.allow_targets.join(", ");
                    if let Some(q) = cfg.quiet_hours {
                        quiet_start = format!("{:02}:{:02}", q.start_hour, q.start_minute);
                        quiet_end = format!("{:02}:{:02}", q.end_hour, q.end_minute);
                    }
                }
                NodeKind::QuotaRouter(cfg) if self.form_quota_node.is_none() => {
                    self.form_quota_node = Some(node.id.clone());
                    self.form_keep_awake = cfg.keep_awake;
                    self.form_agents = cfg.agents.clone();
                    if let Some(first) = cfg.agents.first() {
                        reserve_5h = first.reserve_5h_pct.to_string();
                    }
                }
                NodeKind::Agent(cfg) if self.form_agent_node.is_none() => {
                    self.form_agent_node = Some(node.id.clone());
                    prompt = cfg.prompt.clone();
                    self.form_agent_selection = cfg.agent.clone();
                    self.form_sandbox = cfg.sandbox;
                }
                NodeKind::Approval(cfg) => {
                    if cfg.mode == ApprovalMode::FullAutonomy && !flow.is_full_autonomy_valid() {
                        self.form_approval_mode = ApprovalMode::RequireApproval;
                        self.autonomy_revoked_notice = true;
                    } else {
                        self.form_approval_mode = cfg.mode;
                    }
                }
                _ => {}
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
        self.form_reserve_5h_initial = reserve_5h;
        self.dirty = false;
        self.loading_form = false;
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
        let reserve_text = self.reserve_5h_input.read(cx).text();
        let mut agents = self.form_agents.clone();
        apply_reserve_override(&mut agents, &reserve_text, &self.form_reserve_5h_initial);

        for node in &mut flow.nodes {
            if let Some(title) = self.pending_node_titles.get(&node.id)
                && !title.trim().is_empty()
            {
                node.title = title.trim().to_string();
            }
            match &mut node.kind {
                NodeKind::Trigger(cfg) if self.form_trigger_node.as_ref() == Some(&node.id) => {
                    if !self.form_trigger_id.is_empty() {
                        cfg.trigger_id = self.form_trigger_id.clone();
                    }
                    cfg.filter_self = self.form_filter_self;
                    if PausePolicyChoice::from_policy(cfg.pause_policy) != self.form_pause_policy {
                        cfg.pause_policy = self.form_pause_policy.to_policy();
                    }
                }
                NodeKind::Guard(cfg) if self.form_guard_node.as_ref() == Some(&node.id) => {
                    cfg.cooldown_secs = cooldown_secs;
                    cfg.max_streak = max_streak;
                    cfg.allow_targets = allow_targets.clone();
                    cfg.quiet_hours = quiet_hours;
                }
                NodeKind::QuotaRouter(cfg) if self.form_quota_node.as_ref() == Some(&node.id) => {
                    cfg.keep_awake = self.form_keep_awake;
                    if !agents.is_empty() {
                        cfg.agents = agents.clone();
                    }
                }
                NodeKind::Agent(cfg) if self.form_agent_node.as_ref() == Some(&node.id) => {
                    cfg.prompt = prompt.clone();
                    cfg.agent = self.form_agent_selection.clone();
                    cfg.sandbox = self.form_sandbox;
                }
                NodeKind::Approval(cfg) => {
                    cfg.mode = self.form_approval_mode;
                }
                NodeKind::PluginAction(cfg) if cfg.write => {
                    cfg.approval = self.form_approval_mode;
                }
                _ => {}
            }
        }

        if self.form_approval_mode == ApprovalMode::RequireApproval {
            flow.revoke_full_autonomy();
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
        if let Some(router) = updated.nodes.iter().find_map(|n| match &n.kind {
            NodeKind::QuotaRouter(cfg) => Some(cfg),
            _ => None,
        }) {
            self.form_agents = router.agents.clone();
            if let Some(first) = router.agents.first() {
                self.form_reserve_5h_initial = first.reserve_5h_pct.to_string();
            }
        }
        self.pending_node_titles.clear();
        self.dirty = false;
        model.update(cx, |m, cx| m.save_flow(updated, cx));
        cx.notify();
    }

    pub(super) fn create_template(&mut self, kind: TemplateKind, cx: &mut Context<Self>) {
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
        self.selected_node = None;
        self.inspector_open = false;
        self.highlighted_run = None;
        self.dirty = false;
        self.measured_heights.borrow_mut().clear();
        self.needs_fit = true;
        model.update(cx, |m, cx| m.save_flow(flow, cx));
        cx.notify();
    }

    pub(super) fn request_delete_selected(&mut self, window: &mut Window, cx: &mut Context<Self>) {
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
                    this.inspector_open = false;
                    this.selected_node = None;
                    if let Some(model) = this.model(cx) {
                        model.update(cx, |m, cx| m.delete_flow(flow_id, cx));
                    }
                });
            }
        })
        .detach();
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
                let (state, label) = if is_err {
                    (LiveNodeState::Failed, tr("Failed").to_string())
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
}

impl Render for FlowsView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ui = Theme::ui(cx);
        let style = ui::style(cx);
        let flow = self.current_flow(cx);
        let kill_switch = self
            .model(cx)
            .is_some_and(|m| m.read(cx).snapshot().kill_switch);

        // Compute viewport dimensions (prefer real measured canvas bounds, fallback to window size).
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

        // Keep layout clean on very tight viewports (e.g. 200% scale 604×400).
        if vh < 440.0 && self.inspector_open && self.pulse_open {
            self.pulse_open = false;
        }

        let left_t = self.left_glide.sample(self.left_menu_open, window);
        let pulse_t = self.pulse_glide.sample(self.pulse_open, window);
        let inspector_t = self.inspector_glide.sample(self.inspector_open, window);
        if !self.inspector_open && inspector_t <= 0.001 {
            self.leaving_inspector_node = None;
        }

        let metrics = OverlayMetrics::compute(
            vw,
            vh,
            style,
            self.left_menu_open,
            self.pulse_open,
            self.inspector_open,
            left_t,
            pulse_t,
            inspector_t,
        );

        // Auto-fit once when a flow is newly loaded/switched; completes immediately as soon as
        // real viewport bounds are known (zero idle animation frames).
        if self.needs_fit
            && let Some(flow_ref) = flow.as_ref()
        {
            let agent_count = crate::agent_registry::enabled_factories(cx).len().max(1);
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

        // Strictly cap wire-pulse ticks to 30 fps ONLY while a run is actively executing;
        // dropping the task immediately when idle guarantees 0 idle frames.
        let want_pulse = trace.as_ref().is_some_and(|t| t.running) && crate::motion::enabled();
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
            .track_focus(&self.focus_handle)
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
            // Stop-All alert banner floating cleanly at top-center when kill switch is active
            .when(kill_switch, |root| {
                root.child(
                    div()
                        .absolute()
                        .top(px(if style == UiStyle::Flat { 52.0 } else { 58.0 }))
                        .left(px(metrics.pulse_left() + 8.0))
                        .right(px(metrics.margin + 8.0))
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
            // 1. Left floating/docked menu and/or collapsed top-left pill (gliding transition)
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
                metrics,
                style,
                ui,
                cx,
            ))
    }
}

// --- Shared localization & formatting helpers ---

pub(super) fn plugin_short_name(plugin_id: &str) -> &'static str {
    match plugin_id {
        "flux.fluxgram" => "FluxGram",
        "flux.yandex" => tr("Yandex Tracker"),
        "flux.remote" => "Flux Remote",
        _ => tr("Plugin"),
    }
}

pub(super) fn trigger_label(trigger_id: &str) -> &'static str {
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

pub(super) fn port_label(port_id: &str) -> &'static str {
    match port_id {
        "out" => tr("event"),
        "pass" => tr("pass"),
        "skip" => tr("skip"),
        "ok" => tr("quota ok"),
        "pause" => tr("paused"),
        "done" => tr("finished"),
        "approved" => tr("approved"),
        "rejected" => tr("rejected"),
        "code" => tr("code"),
        "chat" => tr("chat"),
        "reply" => tr("reply"),
        "ignore" => tr("ignore"),
        "answer" => tr("answer"),
        "fix" => tr("fix"),
        _ => tr("next"),
    }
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
        let mut agents = crate::flow_templates::default_candidates(&[]);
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
}
