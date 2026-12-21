use flux_agent::mcp::ToolSpec;
use flux_plugin::api::tools::{ConfirmChoice, Confirmation, ToolOutput as PluginOutput};
use gpui::{App, Context, Subscription, WeakEntity};
use serde_json::Value;

use crate::agents::api::{CallEnd, CardShown, FlowToolFilter, PluginTool, StepOutput};
use crate::agents::session::ClaudeSession;

/// Per-session contract between an agent session and plugin-provided MCP tools (API 0.5+).
pub trait SessionToolHost {
    fn set_flow_filter(&mut self, filter: Option<FlowToolFilter>);

    /// Validates a flow session's MCP plugin tool call against the active filter before dispatch.
    /// Returns `Ok(is_foreign_text)` when allowed, or `Err(reason)` when blocked.
    fn check_flow_call(&self, name: &str, input: &Value) -> Result<bool, String>;

    /// Refreshes the list of plugin tools offered to a session starting now.
    fn refresh(&mut self, taken: &[String], cx: &mut App) -> Vec<ToolSpec>;

    /// Looks up a plugin tool by its MCP server name (e.g. `"fluxgram_read_chat"`).
    fn tool(&self, name: &str) -> Option<&PluginTool>;

    /// Looks up a plugin tool by the chat step's full tool name (`mcp__flux__...`).
    fn of_step(&self, tool_name: &str) -> Option<&PluginTool>;

    /// Returns the rendered summary/detail/excerpt for an answered plugin step.
    fn output(&self, tool_use_id: &str) -> Option<StepOutput>;

    /// Returns the active plugin confirmation card for `request`, if any.
    fn card(&self, request: &str) -> Option<(&PluginTool, &Confirmation)>;

    /// Dispatches a tool call to its owning plugin instance or service.
    fn start_call(
        &mut self,
        request: &str,
        name: &str,
        input: Value,
        tool_use_id: Option<String>,
        session: WeakEntity<ClaudeSession>,
        cx: &mut App,
    ) -> Result<(), String>;

    /// Records the plugin's answer to `call`, returning `(request_id, had_card)`.
    fn answered(&mut self, call: u64, output: &PluginOutput) -> Option<(String, bool)>;

    /// Attaches a confirmation card to an in-flight `call`.
    fn show_card(&mut self, call: u64, card: Confirmation) -> Option<CardShown>;

    /// Delivers the user's decision on `request`'s confirmation card to the plugin.
    fn choose(&mut self, request: &str, choice: ConfirmChoice, cx: &mut App) -> bool;

    /// Cancels in-flight calls (all or only `plugin`'s), returning `(request_id, had_card)` pairs.
    fn end_calls(
        &mut self,
        plugin: Option<&str>,
        end: CallEnd,
        cx: &mut App,
    ) -> Vec<(String, bool)>;

    /// Cancels an in-flight call withdrawn by the CLI, returning `Some(had_card)`.
    fn withdraw(&mut self, request: &str, cx: &mut App) -> Option<bool>;

    /// Subscribes `session` to plugin-stop notifications so in-flight calls fail immediately.
    fn watch_plugin_stopped(&self, cx: &mut Context<ClaudeSession>) -> Option<Subscription>;
}
