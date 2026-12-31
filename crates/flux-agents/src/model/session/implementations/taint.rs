//! Text of other people in a chat: a web page, a ticket, a message, a tool nobody here wrote. It may
//! ask the agent for things in its own name, so what runs or evaluates code through Flux is closed
//! to the chat from then on ([`AgentSession::approve_tool`]); what only reads stays open.

use flux_agent::{AgentEvent, Entry, EntryKind, ToolCall, ToolEntry, ToolState};
use gpui::Context;

use crate::api::{BlockedCall, PluginTool, SessionEvent, TaintSource, ToolApproval};
use crate::model::session::{AgentSession, is_web_tool};

/// Flux's own tools that show a page: the page may have come from anywhere.
const PAGE_TOOLS: [&str; 4] = [
    "board_dom",
    "board_errors",
    "board_snapshot",
    "reload_board",
];

/// Whose text a tool brings into the conversation; none — the project's or Flux's own. `plugin` —
/// the plugin's tool behind the name. A tool Flux knows nothing about counts as somebody else's.
pub(in crate::model::session) fn brings_text_of(
    name: &str,
    plugin: Option<&PluginTool>,
) -> Option<TaintSource> {
    if let Some(plugin) = plugin {
        let from = || TaintSource::Plugin(plugin.plugin_name.to_string());
        return plugin.foreign_text.then(from);
    }
    if is_web_tool(name) {
        return Some(TaintSource::Web);
    }
    if let Some(tool) = flux_agent::mcp::flux_tool(name) {
        if PAGE_TOOLS.contains(&tool) {
            return Some(TaintSource::Page);
        }
        // A plugin's tool in a chat of another day: the plugin is gone, its answer isn't.
        let known = crate::model::tools::is_own_tool(tool);
        return (!known).then(|| TaintSource::Plugin(tool.to_owned()));
    }
    // `mcp__github__get_issue`, or `mcp_github_get_issue` with some agents.
    let server = match name.strip_prefix("mcp__") {
        Some(rest) => rest.split("__").next(),
        None => name.strip_prefix("mcp_")?.split('_').next(),
    };
    Some(TaintSource::Server(server.unwrap_or_default().to_owned()))
}

/// The step whose answer has come with this event.
pub(in crate::model::session) fn ended_step(event: &AgentEvent) -> Option<String> {
    match event {
        AgentEvent::ToolUpdate {
            tool_use_id,
            result: Some(_),
            ..
        } => Some(tool_use_id.clone()),
        _ => None,
    }
}

impl AgentSession {
    /// The first text from outside this chat has read; none — it has read nobody's.
    pub fn taint(&self) -> Option<&TaintSource> {
        self.taint.source.as_ref()
    }

    /// The answer of a step is in the conversation.
    pub(in crate::model::session) fn note_text_of_step(
        &mut self,
        step: &str,
        cx: &mut Context<Self>,
    ) {
        if self.is_flow() || self.taint.source.is_some() {
            return;
        }
        let from = self.model.tool(step).and_then(|step| self.text_of(step));
        if let Some(source) = from {
            self.note_foreign_text(source, cx);
        }
    }

    /// A conversation of another day has been read: what it had read counts today too.
    pub(in crate::model::session) fn note_text_read_before(&mut self, cx: &mut Context<Self>) {
        fn first(session: &AgentSession, entries: &[Entry]) -> Option<TaintSource> {
            entries.iter().find_map(|entry| match &entry.kind {
                EntryKind::Tool(step) => session
                    .text_of(step)
                    .or_else(|| first(session, &step.children)),
                _ => None,
            })
        }
        if self.taint.source.is_none()
            && let Some(source) = first(self, &self.model.entries)
        {
            self.note_foreign_text(source, cx);
        }
    }

    /// Whose text the answer of a step is. A call the user refused has brought nothing.
    fn text_of(&self, step: &ToolEntry) -> Option<TaintSource> {
        if step.state == ToolState::Denied {
            return None;
        }
        if matches!(
            step.call,
            ToolCall::WebFetch { .. } | ToolCall::WebSearch { .. }
        ) {
            return Some(TaintSource::Web);
        }
        brings_text_of(&step.name, self.plugin_tools.of_step(&step.name))
    }

    /// The conversation has text of other people from now on.
    pub(crate) fn note_foreign_text(&mut self, source: TaintSource, cx: &mut Context<Self>) {
        if self.is_flow() || self.taint.source.is_some() {
            return;
        }
        self.taint.source = Some(source);
        cx.emit(SessionEvent::Changed);
        cx.notify();
    }

    /// The last call refused because of that text, for the note in the chat.
    pub fn blocked_call(&self) -> Option<&BlockedCall> {
        self.taint.blocked.as_ref()
    }

    pub(in crate::model::session) fn note_blocked(
        &mut self,
        approval: &ToolApproval,
        source: TaintSource,
        cx: &mut Context<Self>,
    ) {
        self.taint.blocked = Some(BlockedCall {
            tool: approval.tool.clone(),
            code: approval.code.clone(),
            source,
        });
        cx.emit(SessionEvent::Changed);
        cx.notify();
    }

    /// The user has read the note.
    pub fn dismiss_blocked_call(&mut self, cx: &mut Context<Self>) {
        if self.taint.blocked.take().is_some() {
            cx.emit(SessionEvent::Changed);
            cx.notify();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plugin(foreign_text: bool) -> PluginTool {
        PluginTool {
            name: "yandex_get_task".into(),
            plugin: "flux.yandex".into(),
            tool: "get_task".into(),
            title: "Get Task".into(),
            plugin_name: "Tracker".into(),
            icon: None,
            write: false,
            target_arg: None,
            foreign_text,
            use_service: false,
        }
    }

    #[test]
    fn pages_tickets_and_unknown_tools_bring_somebody_elses_text() {
        let from = |name: &str| brings_text_of(name, None);
        assert_eq!(from("WebFetch"), Some(TaintSource::Web));
        assert_eq!(from("mcp__flux__board_dom"), Some(TaintSource::Page));
        assert_eq!(
            from("mcp__github__get_issue"),
            Some(TaintSource::Server("github".into()))
        );
        assert_eq!(
            from("mcp_github_get_issue"),
            Some(TaintSource::Server("github".into()))
        );
        assert_eq!(
            from("mcp__flux__yandex_get_task"),
            Some(TaintSource::Plugin("yandex_get_task".into()))
        );
        let tracker = Some(TaintSource::Plugin("Tracker".into()));
        assert_eq!(
            brings_text_of("yandex_get_task", Some(&plugin(true))),
            tracker
        );
    }

    #[test]
    fn the_project_and_flux_itself_do_not() {
        for name in [
            "Read",
            "Bash",
            "Edit",
            "mcp__flux__get_diagnostics",
            "mcp__flux__run_get_output",
            "mcp__flux__debug_evaluate",
            "mcp__flux__spawn_agent",
            "mcp__flux__show_board",
            "mcp_flux_send_remote_photo",
        ] {
            assert_eq!(brings_text_of(name, None), None, "{name}");
        }
        assert_eq!(brings_text_of("yandex_note", Some(&plugin(false))), None);
    }
}
