//! Declarative workflow graph model (`flows/*.json`, `project-groups.json`).
//!
//! A [`Flow`] is pure JSON data: nodes, directed edges by port name, visual canvas zones, layout
//! coordinates, and project scope. It is validated before execution to reject cycles, missing
//! endpoints, and duplicate identifiers.

use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};

use flux_agent::AgentId;
use ring::digest::{Context as Sha256Context, SHA256};
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub use crate::api::{
    AgentNodeConfig, AgentSelection, ApprovalConfig, ApprovalMode, Condition, Edge, FlowScope,
    FluxOpConfig, GuardConfig, LayoutPoint, NodeKind, PausePolicy, PluginActionConfig,
    ProjectEntry, QuotaRouterConfig, SandboxProfile, TriggerConfig, WorkKind, Zone, ZoneTone,
};

/// Current schema version written to `flows/*.json`.
pub const FLOW_SCHEMA_VERSION: u32 = 1;

/// Default stale-event cutoff: events older than 30 minutes when received go to the offline digest.
pub const DEFAULT_STALE_AFTER_SECS: u64 = 30 * 60;

/// Default wait limit for [`PausePolicy::WaitUntilStaleThenDigest`] (30 minutes).
pub const DEFAULT_PAUSE_WAIT_SECS: u64 = 30 * 60;

/// Default protected git branches that autonomous push must never target.
pub const DEFAULT_PROTECTED_BRANCHES: &[&str] = &["main", "master", "pre-release"];

/// Stable identifier of a workflow (`"autopilot"`, `"telegram-responder"`, …).
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct FlowId(pub String);

impl FlowId {
    pub fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl From<&str> for FlowId {
    fn from(value: &str) -> Self {
        Self(value.to_string())
    }
}

impl std::fmt::Display for FlowId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

/// Stable identifier of a node within a [`Flow`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct NodeId(pub String);

impl NodeId {
    pub fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl From<&str> for NodeId {
    fn from(value: &str) -> Self {
        Self(value.to_string())
    }
}

impl std::fmt::Display for NodeId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

/// Stable identifier of an edge within a [`Flow`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct EdgeId(pub String);

impl EdgeId {
    pub fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl From<&str> for EdgeId {
    fn from(value: &str) -> Self {
        Self(value.to_string())
    }
}

impl std::fmt::Display for EdgeId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

/// Complete declarative definition of a single automation workflow.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Flow {
    #[serde(default = "default_schema_version")]
    pub schema_version: u32,
    pub id: FlowId,
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub enabled: bool,
    /// Explicit confirmation recorded when the user enabled full-autonomy nodes on this flow.
    #[serde(default)]
    pub full_autonomy_confirmed: bool,
    /// SHA-256 fingerprint of security-relevant node settings when `full_autonomy_confirmed` was
    /// granted. Any later edit to sandbox/push/approval/target fields invalidates confirmation.
    #[serde(default)]
    pub full_autonomy_hash: Option<String>,
    #[serde(default)]
    pub scope: FlowScope,
    /// Bound to a private target (plugin API 0.9, a FluxGram hidden chat): every run of the flow
    /// is private. Set by the Automations window when such a target is bound.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub private: bool,
    /// The bound target ids that came from a private target (plugin API 0.9): `private` is set
    /// while any of them is still bound ([`Flow::sync_private_targets`]).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub private_targets: Vec<String>,
    #[serde(default)]
    pub nodes: Vec<Node>,
    #[serde(default)]
    pub edges: Vec<Edge>,
    #[serde(default)]
    pub zones: Vec<Zone>,
    #[serde(default)]
    pub metadata: HashMap<String, Value>,
    /// Unknown top-level fields preserved across Flux downgrades/upgrades.
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

fn default_schema_version() -> u32 {
    FLOW_SCHEMA_VERSION
}

impl Flow {
    pub fn node(&self, id: &NodeId) -> Option<&Node> {
        self.nodes.iter().find(|n| &n.id == id)
    }

    /// Outgoing edges from `node_id` matching `port` (or matching `"*"` fallback if none exact).
    pub fn outgoing_edges(&self, node_id: &NodeId, port: &str) -> Vec<&Edge> {
        let exact: Vec<&Edge> = self
            .edges
            .iter()
            .filter(|e| &e.from == node_id && e.from_port == port)
            .collect();
        if !exact.is_empty() {
            return exact;
        }
        self.edges
            .iter()
            .filter(|e| &e.from == node_id && e.from_port == "*")
            .collect()
    }

    /// Returns whether any node in this enabled flow asks Flux to prevent idle sleep.
    pub fn wants_keep_awake(&self) -> bool {
        self.enabled
            && self.nodes.iter().any(|n| match &n.kind {
                NodeKind::QuotaRouter(cfg) => cfg.keep_awake,
                _ => false,
            })
    }

    /// Computes a deterministic SHA-256 hex digest of all security-relevant fields in this flow.
    /// Editing any sandbox, git-push, protected-branch, approval, trigger filter, or plugin-action
    /// destination changes this fingerprint and automatically invalidates full-autonomy approval.
    pub fn security_fingerprint(&self) -> String {
        let mut nodes: Vec<&Node> = self.nodes.iter().collect();
        nodes.sort_by(|a, b| a.id.cmp(&b.id));
        let mut ctx = Sha256Context::new(&SHA256);
        for node in nodes {
            ctx.update(node.id.as_str().as_bytes());
            ctx.update(b"\0");
            let security_view = match &node.kind {
                NodeKind::Trigger(cfg) => serde_json::json!({
                    "kind": "trigger",
                    "plugin_id": cfg.plugin_id,
                    "trigger_id": cfg.trigger_id,
                    "filter_self": cfg.filter_self,
                    "stale_after_secs": cfg.stale_after_secs,
                    "coalesce_key_path": cfg.coalesce_key_path,
                    "pause_policy": cfg.pause_policy,
                    "output_port": cfg.output_port,
                    "settings": cfg.settings,
                }),
                NodeKind::Agent(cfg) => serde_json::json!({
                    "kind": "agent",
                    "agent": cfg.agent,
                    "sandbox": cfg.sandbox,
                    "allow_git_push": cfg.allow_git_push,
                    "protected_branches": cfg.protected_branches,
                    "project_override": cfg.project_override,
                    "prompt": cfg.prompt,
                    "max_turns": cfg.max_turns,
                    "default_port": cfg.default_port,
                    "branches": cfg.branches,
                }),
                NodeKind::Approval(cfg) => serde_json::json!({
                    "kind": "approval",
                    "mode": cfg.mode,
                    "title_template": cfg.title_template,
                    "channel_template": cfg.channel_template,
                    "target_template": cfg.target_template,
                    "body_template": cfg.body_template,
                    "allow_edit": cfg.allow_edit,
                }),
                NodeKind::PluginAction(cfg) => serde_json::json!({
                    "kind": "plugin_action",
                    "plugin_id": cfg.plugin_id,
                    "tool_name": cfg.tool_name,
                    "write": cfg.write,
                    "approval": cfg.approval,
                    "target_template": cfg.target_template,
                    "target_arg_field": cfg.target_arg_field,
                    "channel_template": cfg.channel_template,
                    "draft_field": cfg.draft_field,
                    "output_port": cfg.output_port,
                    "arguments_template": cfg.arguments_template,
                }),
                NodeKind::Guard(cfg) => serde_json::json!({
                    "kind": "guard",
                    "allow_targets": cfg.allow_targets,
                    "deny_targets": cfg.deny_targets,
                    "cooldown_secs": cfg.cooldown_secs,
                    "max_streak": cfg.max_streak,
                    "quiet_hours": cfg.quiet_hours,
                    "condition": cfg.condition,
                }),
                NodeKind::QuotaRouter(cfg) => serde_json::json!({
                    "kind": "quota",
                    "agents": cfg.agents,
                    "work_kind": cfg.work_kind,
                    "requires_worktree": cfg.requires_worktree,
                    "pause_policy": cfg.pause_policy,
                    "ok_port": cfg.ok_port,
                    "routes": cfg.routes,
                }),
                NodeKind::FluxOp(cfg) => serde_json::json!({
                    "kind": "flux_op",
                    "op": cfg,
                }),
            };
            if let Ok(bytes) = serde_json::to_vec(&security_view) {
                ctx.update(&bytes);
            }
            ctx.update(b"\n");
        }
        // Only a private flow adds to the digest, so the fingerprints confirmed before 0.9 hold.
        if self.private {
            ctx.update(b"private\n");
        }
        let mut edges: Vec<&Edge> = self.edges.iter().collect();
        edges.sort_by(|a, b| {
            (&a.from, &a.from_port, &a.to, &a.to_port).cmp(&(
                &b.from,
                &b.from_port,
                &b.to,
                &b.to_port,
            ))
        });
        for edge in edges {
            ctx.update(b"edge\0");
            ctx.update(edge.from.as_str().as_bytes());
            ctx.update(b"\0");
            ctx.update(edge.from_port.as_bytes());
            ctx.update(b"\0");
            ctx.update(edge.to.as_str().as_bytes());
            ctx.update(b"\0");
            ctx.update(edge.to_port.as_bytes());
            ctx.update(b"\n");
        }
        let digest = ctx.finish();
        let mut hex = String::with_capacity(digest.as_ref().len() * 2);
        for b in digest.as_ref() {
            use std::fmt::Write as _;
            let _ = write!(&mut hex, "{b:02x}");
        }
        hex
    }

    /// The targets this flow binds explicitly on `plugin_id` (plugin API 0.9, its grants): the
    /// values of `settings.filter[f]` of the plugin's trigger nodes for each of `target_fields`
    /// (a string or an array of strings), and the literal (template-free) values at
    /// `target_arg_field` of the plugin's action nodes. Deduplicated, in graph order.
    pub fn bound_targets(&self, plugin_id: &str, target_fields: &[&str]) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        let mut push = |value: &str| {
            let value = value.trim();
            if !value.is_empty() && !value.contains("{{") && !out.iter().any(|v| v == value) {
                out.push(value.to_string());
            }
        };
        for node in &self.nodes {
            match &node.kind {
                NodeKind::Trigger(cfg) if cfg.plugin_id == plugin_id => {
                    let Some(filter) = cfg.settings.get("filter").and_then(Value::as_object) else {
                        continue;
                    };
                    for field in target_fields {
                        match filter.get(*field) {
                            Some(Value::String(value)) => push(value),
                            Some(Value::Array(values)) => {
                                values.iter().filter_map(Value::as_str).for_each(&mut push)
                            }
                            _ => {}
                        }
                    }
                }
                NodeKind::PluginAction(cfg) if cfg.plugin_id == plugin_id => {
                    if let Some(value) = cfg
                        .target_arg_field
                        .as_deref()
                        .and_then(|field| cfg.arguments_template.get(field))
                        .and_then(Value::as_str)
                    {
                        push(value);
                    }
                }
                _ => {}
            }
        }
        out
    }

    /// Whether the flow binds `id` anywhere: a value of any trigger's `settings.filter` key (a
    /// string or an array of strings), or the literal target argument of an action block.
    /// Independent of plugin manifests, so a flow saved while its plugin is off keeps its
    /// bindings.
    pub fn binds_target(&self, id: &str) -> bool {
        let id = id.trim();
        !id.is_empty()
            && self.nodes.iter().any(|node| match &node.kind {
                NodeKind::Trigger(cfg) => cfg
                    .settings
                    .get("filter")
                    .and_then(Value::as_object)
                    .is_some_and(|filter| {
                        filter.values().any(|value| match value {
                            Value::String(v) => v.trim() == id,
                            Value::Array(values) => values
                                .iter()
                                .any(|v| v.as_str().is_some_and(|v| v.trim() == id)),
                            _ => false,
                        })
                    }),
                NodeKind::PluginAction(cfg) => cfg
                    .target_arg_field
                    .as_deref()
                    .and_then(|field| cfg.arguments_template.get(field))
                    .and_then(Value::as_str)
                    .is_some_and(|v| v.trim() == id),
                _ => false,
            })
    }

    /// Keeps only the `private_targets` still bound somewhere in the flow (deduplicated) and sets
    /// `private` by them: the flow is private while it binds a private target.
    pub fn sync_private_targets(&mut self) {
        let mut kept: Vec<String> = Vec::new();
        for id in std::mem::take(&mut self.private_targets) {
            let id = id.trim().to_string();
            if self.binds_target(&id) && !kept.contains(&id) {
                kept.push(id);
            }
        }
        self.private_targets = kept;
        self.private = !self.private_targets.is_empty();
    }

    /// Marks full autonomy as explicitly confirmed for the current security-relevant graph state.
    pub fn confirm_full_autonomy(&mut self) {
        self.full_autonomy_confirmed = true;
        self.full_autonomy_hash = Some(self.security_fingerprint());
    }

    /// Revokes full autonomy confirmation.
    pub fn revoke_full_autonomy(&mut self) {
        self.full_autonomy_confirmed = false;
        self.full_autonomy_hash = None;
    }

    /// True only when full autonomy was confirmed AND no security-relevant field has changed since.
    pub fn is_full_autonomy_valid(&self) -> bool {
        self.full_autonomy_confirmed
            && self.full_autonomy_hash.as_deref() == Some(self.security_fingerprint().as_str())
    }

    /// Downgrades all approval / plugin-action nodes back to [`ApprovalMode::RequireApproval`] and
    /// clears confirmation whenever full autonomy is no longer valid for the current security
    /// fingerprint. Returns `true` if a downgrade took place.
    pub fn revoke_if_autonomy_invalid(&mut self) -> bool {
        let has_autonomy = self.full_autonomy_confirmed
            || self.nodes.iter().any(|n| match &n.kind {
                NodeKind::Approval(cfg) => cfg.mode == ApprovalMode::FullAutonomy,
                NodeKind::PluginAction(cfg) => cfg.approval == ApprovalMode::FullAutonomy,
                _ => false,
            });
        if !has_autonomy || self.is_full_autonomy_valid() {
            return false;
        }
        for node in &mut self.nodes {
            match &mut node.kind {
                NodeKind::Approval(cfg) => cfg.mode = ApprovalMode::RequireApproval,
                NodeKind::PluginAction(cfg) => cfg.approval = ApprovalMode::RequireApproval,
                _ => {}
            }
        }
        self.revoke_full_autonomy();
        true
    }

    /// Validates structural invariants: non-empty IDs, unique node/edge IDs, valid edge endpoints,
    /// and acyclicity (DAG).
    pub fn validate(&self) -> Result<(), Vec<ValidationError>> {
        let mut errors = Vec::new();
        if self.id.as_str().trim().is_empty() {
            errors.push(ValidationError::EmptyFlowId);
        }
        if !is_safe_identifier(self.id.as_str()) {
            errors.push(ValidationError::InvalidFlowId(self.id.0.clone()));
        }

        let mut node_ids = HashSet::new();
        for node in &self.nodes {
            if node.id.as_str().trim().is_empty() {
                errors.push(ValidationError::EmptyNodeId);
            } else if !node_ids.insert(node.id.clone()) {
                errors.push(ValidationError::DuplicateNodeId(node.id.clone()));
            }
            if let NodeKind::Guard(cfg) = &node.kind
                && let Some(quiet) = cfg.quiet_hours
                && !quiet.is_valid()
            {
                errors.push(ValidationError::InvalidQuietHours {
                    node: node.id.clone(),
                });
            }
        }

        let mut edge_ids = HashSet::new();
        let mut indegree: HashMap<NodeId, usize> =
            node_ids.iter().cloned().map(|id| (id, 0)).collect();
        let mut adj: HashMap<NodeId, Vec<NodeId>> = HashMap::new();

        for edge in &self.edges {
            if edge.id.as_str().trim().is_empty() {
                errors.push(ValidationError::EmptyEdgeId);
            } else if !edge_ids.insert(edge.id.clone()) {
                errors.push(ValidationError::DuplicateEdgeId(edge.id.clone()));
            }
            if !node_ids.contains(&edge.from) {
                errors.push(ValidationError::MissingEdgeEndpoint {
                    edge: edge.id.clone(),
                    node: edge.from.clone(),
                });
            }
            if !node_ids.contains(&edge.to) {
                errors.push(ValidationError::MissingEdgeEndpoint {
                    edge: edge.id.clone(),
                    node: edge.to.clone(),
                });
            }
            if edge.from == edge.to {
                errors.push(ValidationError::SelfLoop {
                    edge: edge.id.clone(),
                    node: edge.from.clone(),
                });
            }
            if node_ids.contains(&edge.from) && node_ids.contains(&edge.to) {
                adj.entry(edge.from.clone())
                    .or_default()
                    .push(edge.to.clone());
                *indegree.entry(edge.to.clone()).or_default() += 1;
            }
        }

        // Kahn's algorithm detects any cycle in O(V + E).
        let mut ready: VecDeque<NodeId> = indegree
            .iter()
            .filter(|&(_, &deg)| deg == 0)
            .map(|(id, _)| id.clone())
            .collect();
        let mut visited = 0usize;
        while let Some(id) = ready.pop_front() {
            visited += 1;
            if let Some(neighbors) = adj.get(&id) {
                for next in neighbors {
                    if let Some(deg) = indegree.get_mut(next) {
                        *deg = deg.saturating_sub(1);
                        if *deg == 0 {
                            ready.push_back(next.clone());
                        }
                    }
                }
            }
        }
        if visited < node_ids.len() {
            errors.push(ValidationError::CycleDetected);
        }

        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors)
        }
    }
}

/// Checks whether a flow ID is safe to use as a filename stem (`flows/<id>.json`).
pub fn is_safe_identifier(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 128
        && !id.starts_with('.')
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ValidationError {
    EmptyFlowId,
    InvalidFlowId(String),
    EmptyNodeId,
    DuplicateNodeId(NodeId),
    EmptyEdgeId,
    DuplicateEdgeId(EdgeId),
    MissingEdgeEndpoint { edge: EdgeId, node: NodeId },
    SelfLoop { edge: EdgeId, node: NodeId },
    InvalidQuietHours { node: NodeId },
    CycleDetected,
}

impl std::fmt::Display for ValidationError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::EmptyFlowId => write!(f, "flow id cannot be empty"),
            Self::InvalidFlowId(id) => write!(f, "invalid flow id '{id}'"),
            Self::EmptyNodeId => write!(f, "node id cannot be empty"),
            Self::DuplicateNodeId(id) => write!(f, "duplicate node id '{id}'"),
            Self::EmptyEdgeId => write!(f, "edge id cannot be empty"),
            Self::DuplicateEdgeId(id) => write!(f, "duplicate edge id '{id}'"),
            Self::MissingEdgeEndpoint { edge, node } => {
                write!(f, "edge '{edge}' references unknown node '{node}'")
            }
            Self::SelfLoop { edge, node } => {
                write!(f, "edge '{edge}' forms a self-loop on node '{node}'")
            }
            Self::InvalidQuietHours { node } => {
                write!(
                    f,
                    "node '{node}' has out-of-range quiet hours (hour 0..=23, minute 0..=59)"
                )
            }
            Self::CycleDetected => write!(f, "flow graph contains a cycle"),
        }
    }
}

/// A named group of repositories with routing rules (stored in `project-groups.json`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectGroup {
    pub id: String,
    pub name: String,
    pub projects: Vec<ProjectEntry>,
    #[serde(default)]
    pub rules: Vec<ProjectRouteRule>,
    /// Fallback project ID when no rule matches.
    #[serde(default)]
    pub default_project: Option<String>,
}

impl ProjectGroup {
    /// Resolves a repository path for an event payload, optionally overridden by a node-level
    /// project ID.
    pub fn resolve(
        &self,
        payload: &Value,
        override_project_id: Option<&str>,
    ) -> Option<&ProjectEntry> {
        if let Some(id) = override_project_id
            && let Some(project) = self.projects.iter().find(|p| p.id == id)
        {
            return Some(project);
        }
        for rule in &self.rules {
            if rule.matches(payload)
                && let Some(project) = self.projects.iter().find(|p| p.id == rule.project_id)
            {
                return Some(project);
            }
        }
        if let Some(default_id) = &self.default_project
            && let Some(project) = self.projects.iter().find(|p| &p.id == default_id)
        {
            return Some(project);
        }
        self.projects.first()
    }
}

/// Maps a payload field (e.g. Tracker queue or tag) to a project in a [`ProjectGroup`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectRouteRule {
    /// Dot-separated field path inside the trigger payload (e.g. `"task.queue"`, `"task.tags"`).
    pub field: String,
    /// Value to match (equals string or contained in JSON array of strings).
    pub equals: String,
    pub project_id: String,
}

impl ProjectRouteRule {
    pub fn matches(&self, payload: &Value) -> bool {
        let Some(value) = crate::template::lookup_path(payload, &self.field) else {
            return false;
        };
        match value {
            Value::String(s) => s.eq_ignore_ascii_case(&self.equals),
            Value::Array(items) => items.iter().any(|item| {
                item.as_str()
                    .is_some_and(|s| s.eq_ignore_ascii_case(&self.equals))
            }),
            _ => false,
        }
    }
}

/// A single block on the workflow canvas.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Node {
    pub id: NodeId,
    pub title: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub position: LayoutPoint,
    pub kind: NodeKind,
}

/// Local-time quiet hours (`start_hour:start_minute` to `end_hour:end_minute`).
/// Supports wrap across midnight (e.g. `23:00` to `09:00`).
/// When `start == end`, quiet hours are considered disabled (never active).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuietHours {
    pub start_hour: u8,
    pub start_minute: u8,
    pub end_hour: u8,
    pub end_minute: u8,
}

impl QuietHours {
    pub fn is_valid(&self) -> bool {
        self.start_hour <= 23
            && self.end_hour <= 23
            && self.start_minute <= 59
            && self.end_minute <= 59
    }

    pub fn contains(&self, hour: u8, minute: u8) -> bool {
        if !self.is_valid() {
            return false;
        }
        let now = u16::from(hour) * 60 + u16::from(minute);
        let start = u16::from(self.start_hour) * 60 + u16::from(self.start_minute);
        let end = u16::from(self.end_hour) * 60 + u16::from(self.end_minute);
        if start == end {
            return false;
        }
        if start < end {
            now >= start && now < end
        } else {
            now >= start || now < end
        }
    }

    /// Seconds until quiet hours end from the given local `(hour, minute, second)`.
    pub fn secs_until_end(&self, hour: u8, minute: u8, second: u8) -> u64 {
        let now_secs = u64::from(hour) * 3600 + u64::from(minute) * 60 + u64::from(second);
        let end_secs = u64::from(self.end_hour) * 3600 + u64::from(self.end_minute) * 60;
        if end_secs > now_secs {
            end_secs - now_secs
        } else {
            86_400 - now_secs + end_secs
        }
    }
}

/// One candidate agent in a [`QuotaRouterConfig`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgentCandidate {
    /// Agent factory identifier (`"claude"`, `"gemini"`, …).
    pub agent_id: String,
    /// Reserve of the 5-hour quota window kept untouched for manual work (`0..=100`).
    /// For example, `reserve_5h_pct = 25` stops automation once 5h utilization reaches 75%.
    #[serde(default = "default_reserve_5h_pct")]
    pub reserve_5h_pct: u8,
    /// Optional reserve of the 7-day quota window (`0..=100`). `None` means don't gate on 7d.
    #[serde(default)]
    pub reserve_7d_pct: Option<u8>,
}

fn default_reserve_5h_pct() -> u8 {
    20
}

impl AgentCandidate {
    pub fn id(&self) -> AgentId {
        AgentId::new(self.agent_id.clone())
    }
}

/// Optional route mapping inside a [`QuotaRouterConfig`] so one router can feed distinct branches
/// (e.g. Tracker board → `"code"`, FluxGram message → `"chat"`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct QuotaRouteBranch {
    pub trigger_id: String,
    pub output_port: String,
    #[serde(default)]
    pub work_kind: WorkKind,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_node(id: &str) -> Node {
        Node {
            id: NodeId::from(id),
            title: id.to_string(),
            description: String::new(),
            position: LayoutPoint::default(),
            kind: NodeKind::FluxOp(FluxOpConfig::RouteProjectGroup),
        }
    }

    #[test]
    fn validates_acyclic_flow_and_rejects_cycles() {
        let mut flow = Flow {
            private: false,
            private_targets: Vec::new(),
            schema_version: FLOW_SCHEMA_VERSION,
            id: FlowId::from("valid-flow"),
            name: "Valid".into(),
            description: String::new(),
            enabled: true,
            full_autonomy_confirmed: false,
            full_autonomy_hash: None,
            scope: FlowScope::Global,
            nodes: vec![sample_node("a"), sample_node("b"), sample_node("c")],
            edges: vec![
                Edge {
                    id: EdgeId::from("e1"),
                    from: NodeId::from("a"),
                    from_port: "out".into(),
                    to: NodeId::from("b"),
                    to_port: "in".into(),
                    label: None,
                },
                Edge {
                    id: EdgeId::from("e2"),
                    from: NodeId::from("b"),
                    from_port: "done".into(),
                    to: NodeId::from("c"),
                    to_port: "in".into(),
                    label: None,
                },
            ],
            zones: Vec::new(),
            metadata: HashMap::new(),
            extra: BTreeMap::new(),
        };
        assert!(flow.validate().is_ok());

        flow.edges.push(Edge {
            id: EdgeId::from("e3"),
            from: NodeId::from("c"),
            from_port: "done".into(),
            to: NodeId::from("a"),
            to_port: "in".into(),
            label: None,
        });
        let errs = flow.validate().unwrap_err();
        assert!(errs.contains(&ValidationError::CycleDetected));
    }

    #[test]
    fn rejects_unsafe_flow_ids() {
        assert!(is_safe_identifier("autopilot_v1.0"));
        assert!(!is_safe_identifier("../escape"));
        assert!(!is_safe_identifier(".hidden"));
        assert!(!is_safe_identifier("a/b"));
        assert!(!is_safe_identifier(""));
    }

    #[test]
    fn quiet_hours_handles_overnight_and_daytime_ranges() {
        let night = QuietHours {
            start_hour: 23,
            start_minute: 0,
            end_hour: 9,
            end_minute: 0,
        };
        assert!(night.contains(23, 0));
        assert!(night.contains(2, 30));
        assert!(night.contains(8, 59));
        assert!(!night.contains(9, 0));
        assert!(!night.contains(15, 0));
        assert_eq!(night.secs_until_end(23, 30, 0), 9 * 3600 + 30 * 60);
        assert_eq!(night.secs_until_end(8, 0, 0), 3600);

        let lunch = QuietHours {
            start_hour: 13,
            start_minute: 0,
            end_hour: 14,
            end_minute: 0,
        };
        assert!(lunch.contains(13, 15));
        assert!(!lunch.contains(14, 0));
    }

    #[test]
    fn revoke_if_autonomy_invalid_downgrades_nodes_after_edit() {
        let mut flow = Flow {
            private: false,
            private_targets: Vec::new(),
            schema_version: FLOW_SCHEMA_VERSION,
            id: FlowId::from("auto-downgrade"),
            name: "Demo".into(),
            description: String::new(),
            enabled: true,
            full_autonomy_confirmed: false,
            full_autonomy_hash: None,
            scope: FlowScope::Global,
            nodes: vec![
                Node {
                    id: NodeId::from("g"),
                    title: "Guard".into(),
                    description: String::new(),
                    position: LayoutPoint::default(),
                    kind: NodeKind::Guard(GuardConfig {
                        allow_targets: Vec::new(),
                        deny_targets: Vec::new(),
                        cooldown_secs: 60,
                        max_streak: 3,
                        quiet_hours: None,
                        condition: None,
                    }),
                },
                Node {
                    id: NodeId::from("ap"),
                    title: "Approve".into(),
                    description: String::new(),
                    position: LayoutPoint::default(),
                    kind: NodeKind::Approval(ApprovalConfig {
                        mode: ApprovalMode::FullAutonomy,
                        title_template: "Reply".into(),
                        channel_template: "TG".into(),
                        target_template: "{{trigger.chat}}".into(),
                        body_template: "{{last.text}}".into(),
                        allow_edit: true,
                    }),
                },
                Node {
                    id: NodeId::from("act"),
                    title: "Send".into(),
                    description: String::new(),
                    position: LayoutPoint::default(),
                    kind: NodeKind::PluginAction(PluginActionConfig {
                        plugin_id: "flux.fluxgram".into(),
                        tool_name: "send_message".into(),
                        arguments_template: serde_json::json!({}),
                        write: true,
                        approval: ApprovalMode::FullAutonomy,
                        target_template: Some("{{trigger.chat}}".into()),
                        target_arg_field: Some("chat".into()),
                        channel_template: None,
                        draft_field: Some("text".into()),
                        output_port: "done".into(),
                    }),
                },
            ],
            edges: Vec::new(),
            zones: Vec::new(),
            metadata: HashMap::new(),
            extra: BTreeMap::new(),
        };
        flow.confirm_full_autonomy();
        assert!(!flow.revoke_if_autonomy_invalid());

        // Cosmetic rename preserves valid confirmation.
        flow.name = "Renamed".into();
        assert!(!flow.revoke_if_autonomy_invalid());
        assert!(flow.is_full_autonomy_valid());

        // Changing guard cooldown invalidates and downgrades back to RequireApproval.
        if let NodeKind::Guard(ref mut cfg) = flow.nodes[0].kind {
            cfg.cooldown_secs = 0;
        }
        assert!(flow.revoke_if_autonomy_invalid());
        assert!(!flow.full_autonomy_confirmed);
        assert!(flow.full_autonomy_hash.is_none());
        assert!(matches!(
            &flow.nodes[1].kind,
            NodeKind::Approval(cfg) if cfg.mode == ApprovalMode::RequireApproval
        ));
        assert!(matches!(
            &flow.nodes[2].kind,
            NodeKind::PluginAction(cfg) if cfg.approval == ApprovalMode::RequireApproval
        ));

        // Rewiring edges also invalidates full autonomy confirmation.
        if let NodeKind::Approval(ref mut cfg) = flow.nodes[1].kind {
            cfg.mode = ApprovalMode::FullAutonomy;
        }
        flow.confirm_full_autonomy();
        assert!(flow.is_full_autonomy_valid());
        flow.edges.push(Edge {
            id: EdgeId::from("e-bypass"),
            from: NodeId::from("g"),
            from_port: "pass".into(),
            to: NodeId::from("act"),
            to_port: "in".into(),
            label: None,
        });
        assert!(flow.revoke_if_autonomy_invalid());
        assert!(!flow.full_autonomy_confirmed);

        // Editing approval draft body template also invalidates full autonomy confirmation.
        if let NodeKind::Approval(ref mut cfg) = flow.nodes[1].kind {
            cfg.mode = ApprovalMode::FullAutonomy;
        }
        flow.confirm_full_autonomy();
        assert!(flow.is_full_autonomy_valid());
        if let NodeKind::Approval(ref mut cfg) = flow.nodes[1].kind {
            cfg.body_template = "{{trigger.text}}".into();
        }
        assert!(flow.revoke_if_autonomy_invalid());
        assert!(!flow.full_autonomy_confirmed);
    }

    #[test]
    fn bound_targets_collect_trigger_filters_and_literal_action_targets() {
        let trigger = |id: &str, plugin: &str, settings: Value| Node {
            id: NodeId::from(id),
            title: id.into(),
            description: String::new(),
            position: LayoutPoint::default(),
            kind: NodeKind::Trigger(TriggerConfig {
                plugin_id: plugin.into(),
                trigger_id: "new-message".into(),
                settings,
                filter_self: true,
                stale_after_secs: 0,
                coalesce_key_path: None,
                pause_policy: PausePolicy::default(),
                output_port: "out".into(),
            }),
        };
        let action = |id: &str, chat: &str| Node {
            id: NodeId::from(id),
            title: id.into(),
            description: String::new(),
            position: LayoutPoint::default(),
            kind: NodeKind::PluginAction(PluginActionConfig {
                plugin_id: "flux.fluxgram".into(),
                tool_name: "send_message".into(),
                arguments_template: serde_json::json!({ "chat": chat, "text": "hi" }),
                write: true,
                approval: ApprovalMode::RequireApproval,
                target_template: None,
                target_arg_field: Some("chat".into()),
                channel_template: None,
                draft_field: Some("text".into()),
                output_port: "done".into(),
            }),
        };
        let mut flow: Flow = serde_json::from_value(serde_json::json!({
            "id": "f", "name": "f"
        }))
        .unwrap();
        flow.nodes = vec![
            trigger(
                "t1",
                "flux.fluxgram",
                serde_json::json!({ "filter": { "chat": ["1:-100", "hidden:x"], "kind": "group" } }),
            ),
            trigger(
                "t2",
                "flux.fluxgram",
                serde_json::json!({ "filter": { "chat": "1:-100" } }),
            ),
            trigger(
                "t3",
                "flux.yandex",
                serde_json::json!({ "filter": { "chat": "DE-1" } }),
            ),
            action("a1", "{{trigger.chat}}"),
            action("a2", "1:42"),
        ];
        assert_eq!(
            flow.bound_targets("flux.fluxgram", &["chat"]),
            ["1:-100", "hidden:x", "1:42"]
        );
        assert_eq!(flow.bound_targets("flux.yandex", &["chat"]), ["DE-1"]);
        assert!(flow.bound_targets("flux.fluxgram", &[]).len() == 1);

        // A private flow changes the fingerprint; a flow that isn't keeps its old one.
        let before = flow.security_fingerprint();
        flow.private = true;
        assert_ne!(flow.security_fingerprint(), before);

        // Private targets: kept while bound anywhere (a filter of any plugin, a literal action
        // target), deduplicated; `private` follows them.
        assert!(flow.binds_target("hidden:x"));
        assert!(flow.binds_target("1:42"));
        assert!(!flow.binds_target("hidden:gone"));
        flow.private_targets = vec![
            "hidden:x".into(),
            "hidden:gone".into(),
            " hidden:x ".into(),
            "1:42".into(),
        ];
        flow.sync_private_targets();
        assert_eq!(flow.private_targets, ["hidden:x", "1:42"]);
        assert!(flow.private);
        flow.nodes
            .retain(|n| n.id.as_str() != "a2" && n.id.as_str() != "t1");
        flow.sync_private_targets();
        assert!(flow.private_targets.is_empty());
        assert!(!flow.private);
        // Never written when empty.
        let json = serde_json::to_value(&flow).unwrap();
        assert!(json.get("private_targets").is_none());
    }
}
