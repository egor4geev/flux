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

impl tools::Host for State {
    fn respond(&mut self, call: u64, output: tools::ToolOutput) {
        let host = &mut self.host;
        if !host.tool_calls.remove(&call) {
            return host.warn(&format!("tools.respond: the call {call} is gone"));
        }
        host.call(HostCall::ToolRespond { call, output });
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
