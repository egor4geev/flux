use flux_agent::mcp::{self, ToolSpec};
use flux_plugin::api::events::Event;
use flux_plugin::api::tools::{ConfirmChoice, Confirmation, ToolCall, ToolOutput as PluginOutput};
use gpui::{App, WeakEntity};
use serde_json::Value;

use crate::agents::session::ClaudeSession;
use crate::plugins::api::{CallEnd, FlowToolFilter, PluginTool};
use crate::plugins::model::tools::{
    Calls, CardShown, PendingCall, Route, RouteOwner, RouteTarget, SessionTools, StepOutput,
    check_filter, forget_route, list, next_id, route_target, runs_plugin, send_target,
    window_running,
};
use crate::plugins::{PluginStore, plugin_services};

impl SessionTools {
    pub fn new(store: Option<WeakEntity<PluginStore>>) -> Self {
        SessionTools {
            store,
            ..SessionTools::default()
        }
    }

    pub fn store(&self) -> Option<&WeakEntity<PluginStore>> {
        self.store.as_ref()
    }

    pub fn set_flow_filter(&mut self, filter: Option<FlowToolFilter>) {
        self.flow_filter = filter;
    }

    /// Validates a flow session's MCP plugin tool call against [`FlowToolFilter`] before dispatch.
    /// Returns `Ok(is_foreign_text)` when allowed, or `Err(reason)` when blocked.
    pub fn check_flow_call(&self, name: &str, input: &Value) -> Result<bool, String> {
        let Some(tool) = self.tool(name) else {
            return Err(format!("Flux has no tool {name}."));
        };
        if let Some(filter) = &self.flow_filter {
            check_filter(tool, input, filter)?;
        }
        Ok(tool.foreign_text)
    }

    /// The tools of the plugins running in the window (and API ≥ 0.8 tool services), for a process
    /// about to start; the names don't clash with `taken` (Flux's own tools). Their specs join the
    /// server.
    pub fn refresh(&mut self, taken: &[String], cx: &mut App) -> Vec<ToolSpec> {
        let store = self.store.as_ref().and_then(WeakEntity::upgrade);
        let (tools, specs) = list(
            store.as_ref().map(|s| s.read(cx)),
            self.flow_filter.as_ref(),
            taken,
            cx,
        );
        self.tools = tools;
        specs
    }

    /// The plugin's tool behind a name of the server ("fluxgram_read_chat").
    pub fn tool(&self, name: &str) -> Option<&PluginTool> {
        self.tools.iter().find(|tool| tool.name == name)
    }

    /// The plugin's tool behind a step of the chat (`mcp__flux__fluxgram_read_chat`).
    pub fn of_step(&self, tool_name: &str) -> Option<&PluginTool> {
        mcp::flux_tool(tool_name).and_then(|name| self.tool(name))
    }

    /// How an answered step looks, by its tool use id: answered in this run, or kept from an
    /// earlier one (a resumed session).
    pub fn output(&self, tool_use_id: &str) -> Option<StepOutput> {
        if let Some(output) = self.steps.get(tool_use_id) {
            return Some(output.clone());
        }
        self.restored
            .borrow_mut()
            .entry(tool_use_id.to_string())
            .or_insert_with(|| kept::get(tool_use_id).map(|step| StepOutput::of(&step)))
            .clone()
    }

    /// The card of a plugin shown under this request id, with its tool.
    pub fn card(&self, request: &str) -> Option<(&PluginTool, &Confirmation)> {
        self.calls.values().find_map(|call| {
            (call.request == request)
                .then_some(call.card.as_ref())
                .flatten()
                .map(|card| (&call.tool, card))
        })
    }

    /// Hands a call to the plugin's service (API ≥ 0.8) or window instance: `Err` — why it can't
    /// run (Claude gets it at once as the tool's error).
    pub fn start_call(
        &mut self,
        request: &str,
        name: &str,
        input: Value,
        tool_use_id: Option<String>,
        session: WeakEntity<ClaudeSession>,
        cx: &mut App,
    ) -> Result<(), String> {
        let Some(tool) = self.tool(name).cloned() else {
            return Err(format!("Flux has no tool {name}."));
        };
        if let Some(filter) = &self.flow_filter {
            check_filter(&tool, &input, filter)?;
        }
        let target = if tool.use_service
            && plugin_services::service_entry(&tool.plugin, cx)
                .is_some_and(|entry| entry.manifest.supports_service_tools())
        {
            RouteTarget::Service
        } else {
            let own = self
                .store
                .clone()
                .filter(|store| runs_plugin(store, &tool.plugin, cx));
            // A session of an automation or of the builder belongs to no window: the plugin may
            // run in another project's window.
            let store = own.or_else(|| {
                self.flow_filter
                    .is_some()
                    .then(|| window_running(&tool.plugin, cx))
                    .flatten()
            });
            let Some(store) = store else {
                return Err(format!(
                    "The plugin {} isn't running in Flux (it is turned off, starting or stopped).",
                    tool.plugin_name
                ));
            };
            RouteTarget::Window { store }
        };
        let id = next_id();
        if let Some(grants) = self
            .flow_filter
            .as_ref()
            .and_then(|filter| filter.grants.get(&*tool.plugin))
        {
            flux_plugin::automation::set_call_grants(&tool.plugin, id, grants.clone());
        }
        cx.default_global::<Calls>().0.insert(
            id,
            Route {
                target: target.clone(),
                owner: RouteOwner::Session(session),
                plugin: tool.plugin.clone(),
                tool: tool.tool.clone(),
                foreign_text: tool.foreign_text,
            },
        );
        let event = Event::ToolCalled(ToolCall {
            id,
            tool: tool.tool.clone(),
            arguments: input.to_string(),
        });
        send_target(&target, &tool.plugin, event, cx);
        self.calls.insert(
            id,
            PendingCall {
                request: request.to_string(),
                tool,
                tool_use_id,
                input,
                card: None,
            },
        );
        Ok(())
    }

    /// The plugin answered: the call ends; the request to answer, and whether its card was up.
    pub fn answered(&mut self, call: u64, output: &PluginOutput) -> Option<(String, bool)> {
        let pending = self.calls.remove(&call)?;
        if let Some(id) = &pending.tool_use_id {
            self.steps.insert(id.clone(), StepOutput::of(output));
            if !self
                .flow_filter
                .as_ref()
                .is_some_and(|filter| filter.private)
            {
                kept::keep(id, output);
            }
        }
        Some((pending.request, pending.card.is_some()))
    }

    /// The plugin's card for a call: what the session asks with (`None` — the call is gone).
    /// `Some(false)` — a card was up already and is replaced.
    pub fn show_card(&mut self, call: u64, card: Confirmation) -> Option<CardShown> {
        let pending = self.calls.get_mut(&call)?;
        let replaced = pending.card.replace(card.clone()).is_some();
        Some(CardShown {
            request: pending.request.clone(),
            tool_name: mcp::claude_tool_name(&pending.tool.name),
            tool_use_id: pending.tool_use_id.clone().unwrap_or_default(),
            input: pending.input.clone(),
            title: card.title,
            subtitle: card.subtitle,
            replaced,
        })
    }

    /// The user's choice on the card of `request`: the plugin hears it. False — no such card.
    pub fn choose(&mut self, request: &str, choice: ConfirmChoice, cx: &mut App) -> bool {
        let Some((&id, pending)) = self
            .calls
            .iter_mut()
            .find(|(_, call)| call.request == request)
        else {
            return false;
        };
        if pending.card.take().is_none() {
            return false;
        }
        let plugin = pending.tool.plugin.clone();
        let target = route_target(id, cx).or_else(|| {
            self.store
                .clone()
                .map(|store| RouteTarget::Window { store })
        });
        if let Some(target) = target {
            send_target(&target, &plugin, Event::ToolConfirmed((id, choice)), cx);
        }
        true
    }

    /// Ends the calls in progress (of `plugin` only, when given): the plugin hears it unless it
    /// stopped. The requests to answer or forget, with whether their cards were up.
    pub fn end_calls(
        &mut self,
        plugin: Option<&str>,
        end: CallEnd,
        cx: &mut App,
    ) -> Vec<(String, bool)> {
        let ids: Vec<u64> = self
            .calls
            .iter()
            .filter(|(_, call)| plugin.is_none_or(|plugin| *call.tool.plugin == *plugin))
            .map(|(id, _)| *id)
            .collect();
        let mut ended = Vec::new();
        for id in ids {
            let Some(pending) = self.calls.remove(&id) else {
                continue;
            };
            let target = forget_route(id, cx).map(|route| route.target);
            if end != CallEnd::PluginStopped
                && let Some(target) = target
            {
                send_target(&target, &pending.tool.plugin, Event::ToolCancelled(id), cx);
            }
            ended.push((pending.request, pending.card.is_some()));
        }
        ended
    }

    /// The call of a request the CLI withdrew (`control_cancel_request`), if one is in progress.
    pub fn withdraw(&mut self, request: &str, cx: &mut App) -> Option<bool> {
        let id = self
            .calls
            .iter()
            .find(|(_, call)| call.request == request)
            .map(|(id, _)| *id)?;
        let pending = self.calls.remove(&id)?;
        if let Some(route) = forget_route(id, cx) {
            send_target(
                &route.target,
                &pending.tool.plugin,
                Event::ToolCancelled(id),
                cx,
            );
        }
        Some(pending.card.is_some())
    }
}

/// How many answered steps are kept across restarts (the newest), and how much of an excerpt.
pub(in crate::plugins::model::tools) const KEPT_STEPS: usize = 400;

const KEPT_EXCERPT: usize = 16 * 1024;

/// The answered steps' looks kept across restarts (`claude-plugin-steps.json` next to the open
/// sessions' file; in scenarios without one — neither read nor written): the newest
/// [`KEPT_STEPS`], by tool use id, as the plugin gave them (an excerpt cut at [`KEPT_EXCERPT`]).
pub(in crate::plugins::model::tools) mod kept {
    use std::collections::VecDeque;
    use std::sync::Mutex;

    use serde_json::{Value, json};

    use super::{KEPT_EXCERPT, KEPT_STEPS, PluginOutput};

    /// The file's steps, oldest first; read at the first use.
    static STEPS: Mutex<Option<VecDeque<(String, PluginOutput)>>> = Mutex::new(None);

    fn with<T>(f: impl FnOnce(&mut VecDeque<(String, PluginOutput)>) -> T) -> T {
        let mut steps = STEPS
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        f(steps.get_or_insert_with(read))
    }

    pub(super) fn get(tool_use_id: &str) -> Option<PluginOutput> {
        with(|steps| {
            steps
                .iter()
                .rev()
                .find(|(id, _)| id == tool_use_id)
                .map(|(_, output)| output.clone())
        })
    }

    /// Keeps a step's look and writes the file (off the window's thread).
    pub(super) fn keep(tool_use_id: &str, output: &PluginOutput) {
        let Some(file) = crate::agents::history::plugin_steps_path() else {
            return;
        };
        let mut output = output.clone();
        if let Some(excerpt) = output.excerpt.as_mut()
            && excerpt.len() > KEPT_EXCERPT
        {
            let mut cut = KEPT_EXCERPT;
            while !excerpt.is_char_boundary(cut) {
                cut -= 1;
            }
            excerpt.truncate(cut);
        }
        let text = with(|steps| {
            steps.retain(|(id, _)| id != tool_use_id);
            steps.push_back((tool_use_id.to_string(), output));
            while steps.len() > KEPT_STEPS {
                steps.pop_front();
            }
            serialize(steps)
        });
        std::thread::spawn(move || {
            if let Some(folder) = file.parent() {
                let _ = std::fs::create_dir_all(folder);
            }
            let temp = file.with_extension("json.tmp");
            if let Err(error) =
                std::fs::write(&temp, text).and_then(|()| std::fs::rename(&temp, &file))
            {
                log::warn!("{}: {error}", file.display());
            }
        });
    }

    fn read() -> VecDeque<(String, PluginOutput)> {
        crate::agents::history::plugin_steps_path()
            .and_then(|file| {
                std::fs::read_to_string(&file).ok().or_else(|| {
                    crate::agents::history::legacy_plugin_steps_path()
                        .and_then(|legacy| std::fs::read_to_string(legacy).ok())
                })
            })
            .map(|text| parse(&text))
            .unwrap_or_default()
    }

    pub(super) fn parse(text: &str) -> VecDeque<(String, PluginOutput)> {
        let Ok(Value::Array(items)) = serde_json::from_str::<Value>(text) else {
            return VecDeque::new();
        };
        let line = |item: &Value, key: &str| item[key].as_str().map(str::to_string);
        items
            .iter()
            .filter_map(|item| {
                let id = line(item, "id")?;
                let output = PluginOutput {
                    text: String::new(),
                    error: false,
                    summary: line(item, "summary"),
                    detail: line(item, "detail"),
                    excerpt: line(item, "excerpt"),
                };
                Some((id, output))
            })
            .collect()
    }

    pub(super) fn serialize(steps: &VecDeque<(String, PluginOutput)>) -> String {
        let items: Vec<Value> = steps
            .iter()
            .map(|(id, output)| {
                json!({
                    "id": id,
                    "summary": output.summary,
                    "detail": output.detail,
                    "excerpt": output.excerpt,
                })
            })
            .collect();
        serde_json::to_string(&items).unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kept_steps_read_back_as_written() {
        let mut steps = std::collections::VecDeque::new();
        steps.push_back((
            "toolu_1".to_string(),
            PluginOutput {
                text: "for Claude".into(),
                error: false,
                summary: Some("Read 40 messages of «Backend»".into()),
                detail: Some("14:02–14:32".into()),
                excerpt: Some("> Anna: ok".into()),
            },
        ));
        let back = kept::parse(&kept::serialize(&steps));
        assert_eq!(back.len(), 1);
        assert_eq!(back[0].0, "toolu_1");
        assert_eq!(
            back[0].1.summary.as_deref(),
            Some("Read 40 messages of «Backend»")
        );
        assert_eq!(back[0].1.excerpt.as_deref(), Some("> Anna: ok"));
        // The text for Claude isn't kept: the step's look is.
        assert!(back[0].1.text.is_empty());
        assert!(kept::parse("not json").is_empty());
    }
}
