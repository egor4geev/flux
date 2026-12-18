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

/// The structs, one per file.
mod structs {
    pub(super) mod bucket;
    pub(super) mod offered_targets;
    pub(super) mod subscription_registry;
    pub(super) mod target_registry;
    pub(super) mod trigger_listener;
    pub(super) mod trigger_listener_entry;
    pub(super) mod watch;
    pub(super) mod watcher;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    pub(super) mod call_grants;
    pub(super) mod chat_targets;
    pub(super) mod event_watchers;
    pub(super) mod offered_targets;
    pub(super) mod private_approvals;
    pub(super) mod rate_limits;
    pub(super) mod trigger_listener;
    pub(super) mod trigger_subscriptions;
    pub(super) mod watch;
    pub(super) mod wit_conversion;
}

pub(crate) use implementations::call_grants::call_grants;
pub use implementations::call_grants::clear_call_grants;
pub use implementations::call_grants::set_call_grants;
pub use implementations::chat_targets::MAX_LABEL_CHARS;
pub use implementations::chat_targets::MAX_TARGET_TITLE_CHARS;
pub use implementations::chat_targets::MAX_TARGETS;
pub(crate) use implementations::chat_targets::set_targets;
pub use implementations::chat_targets::subscribe_targets;
pub use implementations::chat_targets::targets_for;
pub use implementations::event_watchers::broadcast;
pub use implementations::event_watchers::send_to;
pub(crate) use implementations::event_watchers::watch;
pub use implementations::private_approvals::allow_private_approval;
pub use implementations::private_approvals::forget_private_approval;
pub use implementations::private_approvals::may_resolve_private_approval;
pub(crate) use implementations::rate_limits::take_rate_token;
pub use implementations::trigger_subscriptions::MAX_PAYLOAD_BYTES;
pub use implementations::trigger_subscriptions::MAX_TRIGGER_ATTACHMENT_BYTES;
pub use implementations::trigger_subscriptions::MAX_TRIGGER_ATTACHMENTS;
pub(crate) use implementations::trigger_subscriptions::listen_triggers;
pub use implementations::trigger_subscriptions::set_subscriptions;
pub use implementations::trigger_subscriptions::subscriptions_for;
pub use implementations::wit_conversion::to_wit_approval;
pub(crate) use implementations::wit_conversion::to_wit_status;
pub(crate) use implementations::wit_conversion::to_wit_sub;
pub(crate) use structs::offered_targets::OfferedTargets;
pub(crate) use structs::trigger_listener::TriggerListener;
pub(crate) use structs::watch::Watch;

use implementations::chat_targets::{notify_targets, target_registry};
use implementations::event_watchers::{NEXT_WATCHER, watchers};
use implementations::trigger_subscriptions::subscription_registry;
use implementations::wit_conversion::to_wit_event;
use structs::bucket::Bucket;
use structs::subscription_registry::SubscriptionRegistry;
use structs::target_registry::TargetRegistry;
use structs::trigger_listener_entry::TriggerListenerEntry;
use structs::watcher::Watcher;

pub use crate::api::{
    ApprovalAction, ApprovalItem, AutomationCall, AutomationEvent, AutomationReply,
    AutomationTarget, DigestItem, EmittedTrigger, EngineStatus, EventScope, FlowInfo, FlowNotice,
    MediaAttachment, NoticeKind, TriggerSource, TriggerSub,
};
