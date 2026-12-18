//! `tools` (API 0.5, extended in API 0.8 for service-role tool calls): answers to coding-agent
//! and automation calls of the plugin's tools and cards of the `write` ones. The app delivers a
//! call as `tool-called`; the instance tracks calls in progress ([`HostState::track`]): one that
//! is gone (`tool-cancelled`, or answered already) gets no answer and no card.
//!
//! API 0.8 allows `InstanceRole::Service` instances to respond/confirm when Flux explicitly routes
//! a `tool-called` to the service (only for plugins built for API 0.8+). Older plugins only ever
//! receive `tool-called` in window instances.
//!
//! API 0.9: `call-grants` reads the targets the automation behind a call bound — the app records
//! them before it sends `tool-called` ([`crate::automation::set_call_grants`]); answered at once,
//! without a round trip to the app.

/// The code, by purpose: the WIT interfaces answered for the plugin's `State`, `HostState`'s
/// methods (named as its file), the functions.
mod implementations {
    pub(super) mod host_state;
    pub(super) mod tool_images;
    pub(super) mod tools_host;
}

use implementations::tool_images::valid_image_mime;
