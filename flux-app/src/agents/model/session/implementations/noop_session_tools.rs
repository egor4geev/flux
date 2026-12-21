use flux_agent::mcp::ToolSpec;
use flux_plugin::api::tools::{ConfirmChoice, Confirmation, ToolOutput as PluginOutput};
use gpui::{App, Context, Subscription, WeakEntity};
use serde_json::Value;

use crate::agents::api::{
    CallEnd, CardShown, FlowToolFilter, PluginTool, SessionToolHost, StepOutput,
};
use crate::agents::model::session::{ClaudeSession, NoopSessionTools};

impl SessionToolHost for NoopSessionTools {
    fn set_flow_filter(&mut self, _filter: Option<FlowToolFilter>) {}

    fn check_flow_call(&self, name: &str, _input: &Value) -> Result<bool, String> {
        Err(format!("Flux has no tool {name}."))
    }

    fn refresh(&mut self, _taken: &[String], _cx: &mut App) -> Vec<ToolSpec> {
        Vec::new()
    }

    fn tool(&self, _name: &str) -> Option<&PluginTool> {
        None
    }

    fn of_step(&self, _tool_name: &str) -> Option<&PluginTool> {
        None
    }

    fn output(&self, _tool_use_id: &str) -> Option<StepOutput> {
        None
    }

    fn card(&self, _request: &str) -> Option<(&PluginTool, &Confirmation)> {
        None
    }

    fn start_call(
        &mut self,
        _request: &str,
        name: &str,
        _input: Value,
        _tool_use_id: Option<String>,
        _session: WeakEntity<ClaudeSession>,
        _cx: &mut App,
    ) -> Result<(), String> {
        Err(format!("Flux has no tool {name}."))
    }

    fn answered(&mut self, _call: u64, _output: &PluginOutput) -> Option<(String, bool)> {
        None
    }

    fn show_card(&mut self, _call: u64, _card: Confirmation) -> Option<CardShown> {
        None
    }

    fn choose(&mut self, _request: &str, _choice: ConfirmChoice, _cx: &mut App) -> bool {
        false
    }

    fn end_calls(
        &mut self,
        _plugin: Option<&str>,
        _end: CallEnd,
        _cx: &mut App,
    ) -> Vec<(String, bool)> {
        Vec::new()
    }

    fn withdraw(&mut self, _request: &str, _cx: &mut App) -> Option<bool> {
        None
    }

    fn watch_plugin_stopped(&self, _cx: &mut Context<ClaudeSession>) -> Option<Subscription> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn noop_session_tools_rejects_unknown_calls_and_has_no_state() {
        let mut tools = NoopSessionTools;
        tools.set_flow_filter(None);
        assert!(tools.tool("fluxgram_read_chat").is_none());
        assert!(tools.of_step("mcp__flux__fluxgram_read_chat").is_none());
        assert!(tools.output("tu-1").is_none());
        assert!(tools.card("req-1").is_none());
        assert_eq!(
            tools.check_flow_call("fluxgram_read_chat", &json!({})),
            Err("Flux has no tool fluxgram_read_chat.".into())
        );
        assert!(
            tools
                .answered(
                    1,
                    &PluginOutput {
                        text: "ok".into(),
                        error: false,
                        summary: None,
                        detail: None,
                        excerpt: None,
                    }
                )
                .is_none()
        );
    }
}
