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

use crate::api::bindings::flux::plugin::tools;
use crate::api::events::Event;
use crate::runtime::{HostCall, State};

use super::HostState;

/// Maximum images attached to a single tool reply (API 0.10).
const MAX_TOOL_IMAGES: usize = 4;
/// Maximum encoded size per image attached to a tool reply (4 MB).
const MAX_TOOL_IMAGE_BYTES: usize = 4 << 20;

fn valid_image_mime(mime: &str) -> bool {
    matches!(
        mime,
        "image/jpeg" | "image/png" | "image/webp" | "image/gif"
    )
}

impl tools::Host for State {
    fn respond(&mut self, call: u64, output: tools::ToolOutput) {
        let host = &mut self.host;
        if !host.tool_calls.remove(&call) {
            return host.warn(&format!("tools.respond: the call {call} is gone"));
        }
        host.call(HostCall::ToolRespond {
            call,
            output,
            images: Vec::new(),
        });
    }

    fn respond_with_images(
        &mut self,
        call: u64,
        output: tools::ToolOutput,
        images: Vec<tools::ToolImage>,
    ) {
        let host = &mut self.host;
        if !host.tool_calls.remove(&call) {
            return host.warn(&format!(
                "tools.respond-with-images: the call {call} is gone"
            ));
        }
        let mut kept = Vec::with_capacity(images.len().min(MAX_TOOL_IMAGES));
        for img in images.into_iter().take(MAX_TOOL_IMAGES) {
            if !valid_image_mime(&img.media_type) {
                host.warn(&format!(
                    "tools.respond-with-images: ignoring unsupported media-type \"{}\"",
                    img.media_type
                ));
                continue;
            }
            if img.data.is_empty() || img.data.len() > MAX_TOOL_IMAGE_BYTES {
                host.warn(&format!(
                    "tools.respond-with-images: ignoring image of {} bytes",
                    img.data.len()
                ));
                continue;
            }
            kept.push(img);
        }
        host.call(HostCall::ToolRespond {
            call,
            output,
            images: kept,
        });
    }

    fn confirm(&mut self, call: u64, card: tools::Confirmation) -> Result<(), String> {
        let host = &self.host;
        if !host.tool_calls.contains(&call) {
            return Err(format!("tools.confirm: the call {call} is gone"));
        }
        host.call(HostCall::ToolConfirm {
            call,
            card: Box::new(card),
        });
        Ok(())
    }

    fn call_grants(&mut self, call: u64) -> Vec<String> {
        crate::automation::call_grants(&self.host.id, call)
    }
}

impl HostState {
    /// Follows the calls of Claude's tools an event starts or ends, before the plugin hears it.
    pub(crate) fn track(&mut self, event: &Event) {
        match event {
            Event::ToolCalled(call) => {
                self.tool_calls.insert(call.id);
            }
            Event::ToolCancelled(call) => {
                self.tool_calls.remove(call);
            }
            _ => {}
        }
    }
}
