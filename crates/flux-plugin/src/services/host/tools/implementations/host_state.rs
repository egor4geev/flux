use crate::api::events::Event;
use crate::services::host::HostState;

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
