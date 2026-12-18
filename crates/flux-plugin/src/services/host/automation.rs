//! `automation` host implementation (API 0.8, ADR-045):
//!
//! - `emit` validates `trigger-id` against the manifest's `[[triggers]]`, enforces service-only
//!   emits for `service = true` plugins, forces the manifest's `source` policy, caps payload size
//!   (64 KB) and label length (200 chars), clamps timestamps to `now`, namespaces `event-id` with
//!   the plugin id, applies per-plugin rate limiting, and posts asynchronously (never blocks).
//! - `emit-scoped` (API 0.9) is `emit` with a scope; a `bound` or `private` event must name its
//!   target (`origin-target`).
//! - `subscriptions` returns the active trigger subscriptions from the in-memory registry.
//! - `set-targets` (API 0.9) replaces the plugin's targets offered to the pickers (in memory, gone
//!   with the instance).
//! - Remote control (`watch`, `status`, `set-flow-enabled`, `set-kill-switch`, `resolve-approval`,
//!   `process-digest`, `dismiss-digest`) requires the `automations` permission — except resolving
//!   a private approval Flux delivered to this plugin (API 0.9). All mutating calls are strictly
//!   post-only so a plugin's thread never deadlocks with a running flow.

/// The code, by purpose: the WIT interfaces answered for the plugin's `State`, `HostState`'s
/// methods (named as its file), the functions.
mod implementations {
    pub(super) mod automation_host;
    pub(super) mod host_state;
    pub(super) mod text_and_time;
}

use implementations::text_and_time::{clamp_chars, unix_now};
