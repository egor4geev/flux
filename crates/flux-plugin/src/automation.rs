//! Automations between plugins and Flux's `flux-flow` engine (API 0.8, ADR-045):
//!
//! - Plugins declaring `[[triggers]]` emit [`EmittedTrigger`] events via `automation.emit`
//!   (post-only, rate-limited per plugin, manifest-validated). Active subscriptions are pushed via
//!   [`set_subscriptions`] so idle plugins emit nothing when no enabled flow listens.
//! - Plugins with the `automations` permission (e.g. `flux.remote`) watch and control automations
//!   remotely ([`AutomationCall`], [`AutomationEvent`]): all mutating calls are post-only so a
//!   plugin's thread can never deadlock with a flow calling back into a tool.
//! - API 0.9 (automations bound to chats): an event has an [`EventScope`]; a plugin offers its
//!   targets to the Automations window's pickers ([`targets_for`], [`subscribe_targets`]); the
//!   app tells the plugin which targets the automation behind a tool call bound
//!   ([`set_call_grants`]) and which private approvals it may resolve itself
//!   ([`allow_private_approval`]). All three registries live in memory only.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

use serde_json::Value;

use crate::api::automation as wit;
use crate::api::events::Event;
use crate::runtime::{EventSender, InstanceRole};

/// Maximum JSON payload size accepted from `automation.emit` (64 KB).
pub const MAX_PAYLOAD_BYTES: usize = 64 * 1024;
/// Maximum character length for `label` and `origin_target` on emitted triggers.
pub const MAX_LABEL_CHARS: usize = 200;
/// Token bucket capacity per plugin (burst of events allowed before rate limiting).
const RATE_BUCKET_BURST: f64 = 30.0;
/// Token bucket refill rate per plugin (events per second).
const RATE_REFILL_PER_SEC: f64 = 5.0;
/// The most targets a plugin offers to the pickers (`set-targets`); the rest are dropped.
pub const MAX_TARGETS: usize = 2000;
/// Maximum characters of a target's title and detail (longer ones are cut).
pub const MAX_TARGET_TITLE_CHARS: usize = 200;

/// Who authored the content carried by a trigger event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TriggerSource {
    Author,
    OtherPerson,
    System,
}

/// Which flows may receive an emitted event (API 0.9, `event-scope`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum EventScope {
    /// Every flow listening to the trigger (`emit`).
    #[default]
    Open,
    /// Only flows whose trigger filter names the event's target.
    Bound,
    /// As [`EventScope::Bound`], and the run is private.
    Private,
}

/// Maximum images attached to a single trigger event (API 0.10).
pub const MAX_TRIGGER_ATTACHMENTS: usize = 4;
/// Maximum encoded size per image attached to a trigger event (4 MB).
pub const MAX_TRIGGER_ATTACHMENT_BYTES: usize = 4 << 20;

/// An ephemeral image attachment carried in RAM on a trigger event (API 0.10).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MediaAttachment {
    /// MIME type: `"image/jpeg"`, `"image/png"`, `"image/webp"`, `"image/gif"`.
    pub media_type: String,
    pub data: Vec<u8>,
    pub caption: Option<String>,
}

/// A validated, sanitized trigger event emitted by a plugin.
#[derive(Debug, Clone, PartialEq)]
pub struct EmittedTrigger {
    pub plugin_id: String,
    pub trigger_id: String,
    /// Namespaced as `<plugin_id>:<event_id>` by Flux.
    pub event_id: String,
    /// Clamped by Flux according to the trigger's manifest `source` policy.
    pub source: TriggerSource,
    pub self_echo: bool,
    pub origin_target: Option<String>,
    pub label: String,
    pub payload: Value,
    /// Clamped to `<= now` by Flux.
    pub created_at_unix: u64,
    /// Set when the plugin exceeded its per-plugin rate limit; `flux-app` moves overflow to digest.
    pub rate_limited: bool,
    /// Which flows may receive it (API 0.9); `Bound` and `Private` always carry `origin_target`.
    pub scope: EventScope,
    /// Ephemeral RAM-only image attachments (API 0.10, e.g. photo or video-note storyboard).
    pub attachments: Vec<MediaAttachment>,
}

/// An active trigger subscription advertised to a plugin.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TriggerSub {
    pub trigger_id: String,
    pub settings: String,
}

/// Summary of one configured flow for remote status / `/flows`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlowInfo {
    pub id: String,
    pub name: String,
    pub description: String,
    pub enabled: bool,
    pub paused: bool,
    pub pause_reason: Option<String>,
    pub active_runs: u32,
    pub pending_approvals: u32,
    pub digest_count: u32,
}

/// Pending human approval synced to remote watchers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApprovalItem {
    pub id: String,
    pub flow_id: String,
    pub flow_name: String,
    pub run_id: String,
    pub title: String,
    pub target: Option<String>,
    pub draft_text: String,
    pub allow_edit: bool,
    pub tainted: bool,
    pub created_at_unix: u64,
    pub expires_at_unix: Option<u64>,
}

/// Decision submitted by a remote watcher on an approval card.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ApprovalAction {
    Approve,
    Edit(String),
    Reject,
}

/// Entry in the "While Flux was closed" / paused-overflow digest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DigestItem {
    pub id: String,
    pub flow_id: String,
    pub flow_name: String,
    pub label: String,
    pub reason: String,
    pub count: u32,
    pub added_at_unix: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoticeKind {
    Paused,
    Resumed,
    ApprovalNeeded,
    DigestReady,
    RunFailed,
    KillSwitch,
}

/// Notification sent from the automation engine to remote watchers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlowNotice {
    pub kind: NoticeKind,
    pub flow_id: Option<String>,
    pub title: String,
    pub body: String,
    pub digest_id: Option<String>,
}

/// Snapshot returned by `automation.status()`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EngineStatus {
    pub kill_switch: bool,
    pub flows: Vec<FlowInfo>,
    pub pending_approvals: Vec<ApprovalItem>,
    pub digest: Vec<DigestItem>,
}

/// Calls from `automation` WIT interface to `flux-app`.
#[derive(Debug)]
pub enum AutomationCall {
    Emit(Box<EmittedTrigger>),
    Watch(bool),
    Status,
    SetFlowEnabled {
        flow_id: String,
        enabled: bool,
    },
    SetKillSwitch(bool),
    ResolveApproval {
        approval_id: String,
        action: ApprovalAction,
    },
    ProcessDigest(String),
    DismissDigest(String),
}

/// Replies to synchronous read-only `AutomationCall`s (`Status`).
#[derive(Debug)]
pub enum AutomationReply {
    Status(EngineStatus),
    Failed(String),
}

/// Events broadcast from `flux-app` to instances that called `automation.watch(true)`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AutomationEvent {
    Approval(ApprovalItem),
    ApprovalResolved(String),
    Notice(FlowNotice),
    Changed,
}

// --- Remote watchers (`automation.watch`) ---

static NEXT_WATCHER: AtomicU64 = AtomicU64::new(1);

struct Watcher {
    id: u64,
    plugin: String,
    events: EventSender,
}

fn watchers() -> &'static Mutex<Vec<Watcher>> {
    static LIST: OnceLock<Mutex<Vec<Watcher>>> = OnceLock::new();
    LIST.get_or_init(|| Mutex::new(Vec::new()))
}

/// RAII guard for an instance watching automation events.
pub(crate) struct Watch {
    id: u64,
}

impl Drop for Watch {
    fn drop(&mut self) {
        watchers()
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .retain(|w| w.id != self.id);
    }
}

pub(crate) fn watch(plugin: &str, events: &EventSender) -> Watch {
    let id = NEXT_WATCHER.fetch_add(1, Ordering::Relaxed);
    watchers()
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .push(Watcher {
            id,
            plugin: plugin.to_string(),
            events: events.clone(),
        });
    Watch { id }
}

/// Broadcasts an [`AutomationEvent`] to every instance watching automations.
pub fn broadcast(event: AutomationEvent) {
    let wit_event = to_wit_event(event);
    let list = watchers().lock().unwrap_or_else(|p| p.into_inner());
    for watcher in list.iter() {
        watcher.events.send(wit_event.clone());
    }
}

/// Sends an [`AutomationEvent`] to a specific watching plugin by id.
pub fn send_to(plugin: &str, event: AutomationEvent) {
    let wit_event = to_wit_event(event);
    let list = watchers().lock().unwrap_or_else(|p| p.into_inner());
    for watcher in list.iter() {
        if watcher.plugin == plugin {
            watcher.events.send(wit_event.clone());
        }
    }
}

// --- Active trigger subscriptions (`triggers-changed` & `subscriptions()`) ---

struct TriggerListenerEntry {
    id: u64,
    plugin: String,
    events: EventSender,
}

#[derive(Default)]
struct SubscriptionRegistry {
    by_plugin: HashMap<String, Vec<TriggerSub>>,
    listeners: Vec<TriggerListenerEntry>,
}

fn subscription_registry() -> &'static Mutex<SubscriptionRegistry> {
    static REG: OnceLock<Mutex<SubscriptionRegistry>> = OnceLock::new();
    REG.get_or_init(|| Mutex::new(SubscriptionRegistry::default()))
}

/// RAII guard for a plugin instance that receives `Event::TriggersChanged`.
pub(crate) struct TriggerListener {
    id: u64,
}

impl Drop for TriggerListener {
    fn drop(&mut self) {
        subscription_registry()
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .listeners
            .retain(|entry| entry.id != self.id);
    }
}

pub(crate) fn listen_triggers(
    plugin: &str,
    _role: InstanceRole,
    events: &EventSender,
) -> TriggerListener {
    let id = NEXT_WATCHER.fetch_add(1, Ordering::Relaxed);
    let current = {
        let mut reg = subscription_registry()
            .lock()
            .unwrap_or_else(|p| p.into_inner());
        reg.listeners.push(TriggerListenerEntry {
            id,
            plugin: plugin.to_string(),
            events: events.clone(),
        });
        reg.by_plugin.get(plugin).cloned().unwrap_or_default()
    };
    if !current.is_empty() {
        events.send(Event::TriggersChanged(
            current.into_iter().map(to_wit_sub).collect(),
        ));
    }
    TriggerListener { id }
}

/// Returns active trigger subscriptions for `plugin`.
pub fn subscriptions_for(plugin: &str) -> Vec<TriggerSub> {
    subscription_registry()
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .by_plugin
        .get(plugin)
        .cloned()
        .unwrap_or_default()
}

/// Updates the global active trigger subscription table and notifies every affected plugin instance
/// via `Event::TriggersChanged`.
pub fn set_subscriptions(next: HashMap<String, Vec<TriggerSub>>) {
    let to_notify: Vec<(EventSender, Vec<wit::TriggerSubscription>)> = {
        let mut reg = subscription_registry()
            .lock()
            .unwrap_or_else(|p| p.into_inner());
        let old = std::mem::replace(&mut reg.by_plugin, next);
        let mut out = Vec::new();
        for listener in &reg.listeners {
            let prev = old.get(&listener.plugin).map(Vec::as_slice).unwrap_or(&[]);
            let curr = reg
                .by_plugin
                .get(&listener.plugin)
                .map(Vec::as_slice)
                .unwrap_or(&[]);
            if prev != curr {
                out.push((
                    listener.events.clone(),
                    curr.iter().cloned().map(to_wit_sub).collect(),
                ));
            }
        }
        out
    };
    for (events, subs) in to_notify {
        events.send(Event::TriggersChanged(subs));
    }
}

// --- Targets offered to the pickers (`set-targets`, API 0.9) ---

/// A target (a chat, a task) a plugin offers to the pickers of the Automations window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AutomationTarget {
    /// What a flow stores: the form the plugin's tools take and its triggers' `target-field` holds.
    pub id: String,
    pub title: String,
    pub detail: Option<String>,
    /// Its events reach flows that bind no target.
    pub open: bool,
    /// Binding it makes the flow private (FluxGram's hidden chat, offered only while shown).
    pub private: bool,
}

#[derive(Default)]
struct TargetRegistry {
    /// By plugin: the instance that set them, and the targets.
    by_plugin: HashMap<String, (u64, Vec<AutomationTarget>)>,
    subscribers: Vec<futures::channel::mpsc::UnboundedSender<String>>,
}

fn target_registry() -> &'static Mutex<TargetRegistry> {
    static REG: OnceLock<Mutex<TargetRegistry>> = OnceLock::new();
    REG.get_or_init(|| Mutex::new(TargetRegistry::default()))
}

/// The instance's targets in the registry: dropped with the instance (the plugin stopped,
/// reloaded, turned off), they go — unless another instance of the plugin set newer ones.
pub(crate) struct OfferedTargets {
    id: u64,
    plugin: String,
}

impl Drop for OfferedTargets {
    fn drop(&mut self) {
        let mut reg = target_registry().lock().unwrap_or_else(|p| p.into_inner());
        if reg
            .by_plugin
            .get(&self.plugin)
            .is_some_and(|(owner, _)| *owner == self.id)
        {
            reg.by_plugin.remove(&self.plugin);
            notify_targets(&mut reg, &self.plugin);
        }
    }
}

fn notify_targets(reg: &mut TargetRegistry, plugin: &str) {
    reg.subscribers
        .retain(|tx| tx.unbounded_send(plugin.to_string()).is_ok());
}

/// Replaces `plugin`'s targets (deduplicated by id, capped at [`MAX_TARGETS`], titles cut at
/// [`MAX_TARGET_TITLE_CHARS`]; an empty or over-long id is dropped, never cut) and tells the
/// subscribers. `guard` is the calling instance's slot: reused, or made on the first call.
pub(crate) fn set_targets(
    plugin: &str,
    targets: Vec<AutomationTarget>,
    guard: &mut Option<OfferedTargets>,
) {
    let mut seen = std::collections::HashSet::new();
    let clean: Vec<AutomationTarget> = targets
        .into_iter()
        .filter(|t| {
            let id = t.id.trim();
            !id.is_empty() && id.chars().count() <= MAX_LABEL_CHARS && seen.insert(id.to_string())
        })
        .take(MAX_TARGETS)
        .map(|t| AutomationTarget {
            id: t.id.trim().to_string(),
            title: cut_chars(&t.title, MAX_TARGET_TITLE_CHARS),
            detail: t
                .detail
                .map(|d| cut_chars(&d, MAX_TARGET_TITLE_CHARS))
                .filter(|d| !d.is_empty()),
            open: t.open,
            private: t.private,
        })
        .collect();
    let id = guard
        .get_or_insert_with(|| OfferedTargets {
            id: NEXT_WATCHER.fetch_add(1, Ordering::Relaxed),
            plugin: plugin.to_string(),
        })
        .id;
    let mut reg = target_registry().lock().unwrap_or_else(|p| p.into_inner());
    let changed = reg
        .by_plugin
        .get(plugin)
        .is_none_or(|(_, old)| *old != clean);
    reg.by_plugin.insert(plugin.to_string(), (id, clean));
    if changed {
        notify_targets(&mut reg, plugin);
    }
}

fn cut_chars(text: &str, max_chars: usize) -> String {
    text.trim().chars().take(max_chars).collect()
}

/// The targets `plugin` offers to the pickers right now (empty when it offers none or stopped).
pub fn targets_for(plugin: &str) -> Vec<AutomationTarget> {
    target_registry()
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .by_plugin
        .get(plugin)
        .map(|(_, targets)| targets.clone())
        .unwrap_or_default()
}

/// A stream of plugin ids whose offered targets changed (set, or gone with the instance).
pub fn subscribe_targets() -> futures::channel::mpsc::UnboundedReceiver<String> {
    let (tx, rx) = futures::channel::mpsc::unbounded();
    target_registry()
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .subscribers
        .push(tx);
    rx
}

// --- Grants of the automation behind a tool call (`tools.call-grants`, API 0.9) ---

/// By call id: the plugin the call went to, and the targets its automation binds.
type CallGrants = HashMap<u64, (String, Vec<String>)>;

fn call_grant_registry() -> &'static Mutex<CallGrants> {
    static REG: OnceLock<Mutex<CallGrants>> = OnceLock::new();
    REG.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Records the targets the automation behind tool call `call` of `plugin` bound: set by the app
/// before it sends `tool-called`, cleared with [`clear_call_grants`] when the call ends. No
/// grants — nothing is kept.
pub fn set_call_grants(plugin: &str, call: u64, grants: Vec<String>) {
    let mut reg = call_grant_registry()
        .lock()
        .unwrap_or_else(|p| p.into_inner());
    if grants.is_empty() {
        reg.remove(&call);
    } else {
        reg.insert(call, (plugin.to_string(), grants));
    }
}

/// Forgets the grants of a call that ended (answered, cancelled, its plugin stopped).
pub fn clear_call_grants(call: u64) {
    call_grant_registry()
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .remove(&call);
}

/// The grants of `plugin`'s call `call`; another plugin's call gives none.
pub(crate) fn call_grants(plugin: &str, call: u64) -> Vec<String> {
    call_grant_registry()
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .get(&call)
        .filter(|(owner, _)| owner == plugin)
        .map(|(_, grants)| grants.clone())
        .unwrap_or_default()
}

// --- Private approvals delivered to a plugin (API 0.9) ---

fn private_approval_registry() -> &'static Mutex<HashMap<String, String>> {
    static REG: OnceLock<Mutex<HashMap<String, String>>> = OnceLock::new();
    REG.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Lets `plugin` resolve the private approval `approval_id` the app delivered to it, without the
/// `automations` permission.
pub fn allow_private_approval(plugin: &str, approval_id: &str) {
    private_approval_registry()
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .insert(approval_id.to_string(), plugin.to_string());
}

/// Forgets a private approval that was resolved or expired.
pub fn forget_private_approval(approval_id: &str) {
    private_approval_registry()
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .remove(approval_id);
}

/// Whether `plugin` may resolve `approval_id` as a private approval delivered to it.
pub fn may_resolve_private_approval(plugin: &str, approval_id: &str) -> bool {
    private_approval_registry()
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .get(approval_id)
        .is_some_and(|owner| owner == plugin)
}

// --- Per-plugin token-bucket rate limiter ---

struct Bucket {
    tokens: f64,
    last: Instant,
}

fn rate_buckets() -> &'static Mutex<HashMap<String, Bucket>> {
    static BUCKETS: OnceLock<Mutex<HashMap<String, Bucket>>> = OnceLock::new();
    BUCKETS.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Consumes one token for `plugin`; returns `true` if allowed, `false` if rate-limited.
pub(crate) fn take_rate_token(plugin: &str) -> bool {
    let now = Instant::now();
    let mut map = rate_buckets().lock().unwrap_or_else(|p| p.into_inner());
    let bucket = map.entry(plugin.to_string()).or_insert(Bucket {
        tokens: RATE_BUCKET_BURST,
        last: now,
    });
    let elapsed = now.saturating_duration_since(bucket.last).as_secs_f64();
    bucket.tokens = (bucket.tokens + elapsed * RATE_REFILL_PER_SEC).min(RATE_BUCKET_BURST);
    bucket.last = now;
    if bucket.tokens >= 1.0 {
        bucket.tokens -= 1.0;
        true
    } else {
        false
    }
}

// --- Conversions to WIT types ---

pub(crate) fn to_wit_sub(sub: TriggerSub) -> wit::TriggerSubscription {
    wit::TriggerSubscription {
        trigger_id: sub.trigger_id,
        settings: sub.settings,
    }
}

/// An approval as the plugin API's `approval-item` (for `Event::FlowApproval`).
pub fn to_wit_approval(item: ApprovalItem) -> wit::ApprovalItem {
    wit::ApprovalItem {
        id: item.id,
        flow_id: item.flow_id,
        flow_name: item.flow_name,
        run_id: item.run_id,
        title: item.title,
        target: item.target,
        draft_text: item.draft_text,
        allow_edit: item.allow_edit,
        tainted: item.tainted,
        created_at_unix: item.created_at_unix,
        expires_at_unix: item.expires_at_unix,
    }
}

pub(crate) fn to_wit_notice(notice: FlowNotice) -> wit::FlowNotice {
    wit::FlowNotice {
        kind: match notice.kind {
            NoticeKind::Paused => wit::NoticeKind::Paused,
            NoticeKind::Resumed => wit::NoticeKind::Resumed,
            NoticeKind::ApprovalNeeded => wit::NoticeKind::ApprovalNeeded,
            NoticeKind::DigestReady => wit::NoticeKind::DigestReady,
            NoticeKind::RunFailed => wit::NoticeKind::RunFailed,
            NoticeKind::KillSwitch => wit::NoticeKind::KillSwitch,
        },
        flow_id: notice.flow_id,
        title: notice.title,
        body: notice.body,
        digest_id: notice.digest_id,
    }
}

pub(crate) fn to_wit_status(status: EngineStatus) -> wit::EngineStatus {
    wit::EngineStatus {
        kill_switch: status.kill_switch,
        flows: status
            .flows
            .into_iter()
            .map(|f| wit::FlowInfo {
                id: f.id,
                name: f.name,
                description: f.description,
                enabled: f.enabled,
                paused: f.paused,
                pause_reason: f.pause_reason,
                active_runs: f.active_runs,
                pending_approvals: f.pending_approvals,
                digest_count: f.digest_count,
            })
            .collect(),
        pending_approvals: status
            .pending_approvals
            .into_iter()
            .map(to_wit_approval)
            .collect(),
        digest: status
            .digest
            .into_iter()
            .map(|d| wit::DigestItem {
                id: d.id,
                flow_id: d.flow_id,
                flow_name: d.flow_name,
                label: d.label,
                reason: d.reason,
                count: d.count,
                added_at_unix: d.added_at_unix,
            })
            .collect(),
    }
}

fn to_wit_event(event: AutomationEvent) -> Event {
    match event {
        AutomationEvent::Approval(item) => Event::FlowApproval(to_wit_approval(item)),
        AutomationEvent::ApprovalResolved(id) => Event::FlowApprovalResolved(id),
        AutomationEvent::Notice(notice) => Event::FlowNotice(to_wit_notice(notice)),
        AutomationEvent::Changed => Event::FlowsChanged,
    }
}
