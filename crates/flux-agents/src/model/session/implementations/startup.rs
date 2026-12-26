use crate::model::session::{AgentSession, ReadyTitleAction, SessionOrigin};
use flux_agent::SessionStartOptions;
use gpui::Context;

impl AgentSession {
    /// The chat's field starts with something of its own ([`Self::set_draft`]).
    pub(crate) fn has_draft(&self) -> bool {
        self.draft.is_some()
    }

    pub(in crate::model::session) fn start_options(
        &mut self,
        cx: &mut Context<Self>,
    ) -> SessionStartOptions {
        let claude_settings = flux_base::settings::claude(cx);
        let mut options = self.options.clone();
        options.settings =
            flux_base::agent_registry::agent_settings(self.factory.descriptor().id.as_str(), cx);
        match &self.origin {
            SessionOrigin::User | SessionOrigin::Subagent(_) => {
                options.report_edit_problems = claude_settings.report_problems;
                if claude_settings.flux_tools && self.factory.capabilities().mcp_tools {
                    let mut specs = crate::model::tools::specs_for(&self.origin);
                    let mut taken: Vec<_> = specs.iter().map(|spec| spec.name.clone()).collect();
                    if self.is_subagent() {
                        taken.extend(crate::model::tools::SUBAGENT_NAMES.map(String::from));
                    }
                    specs.extend(self.plugin_tools.refresh(&taken, cx));
                    options.mcp_tools = specs;
                    if !self.is_subagent() && flux_base::settings::agents(cx).flux_instructions {
                        let prompt = options.system_prompt_append.get_or_insert_default();
                        if !prompt.is_empty() {
                            prompt.push_str("\n\n");
                        }
                        prompt.push_str("Flux supports delegation through spawn_agent when appropriate and authorized. Use read_only for inspection, edit only when changes are needed. Final replies arrive automatically. Use get_agent_status for progress and send_agent_message for follow-ups. A partial message is unfinished.");
                    }
                } else {
                    options.mcp_tools.clear();
                }
            }
            SessionOrigin::Flow(policy) => {
                options.report_edit_problems = false;
                options.strip_user_extra_args = true;
                options.settings.extra_args.clear();
                let (builtin_tools, disallowed_tools) = policy.cli_tool_restrictions();
                options.builtin_tools = builtin_tools;
                options.disallowed_tools = disallowed_tools;
                if self.factory.capabilities().mcp_tools {
                    // Only advertise plugin MCP tools allowed by `FlowToolFilter` (built-in
                    // editor workspace tools are not available in detached background runs).
                    options.mcp_tools = self
                        .plugin_tools
                        .refresh(&crate::model::tools::SUBAGENT_NAMES.map(String::from), cx);
                } else {
                    options.mcp_tools.clear();
                }
            }
        }

        if self.is_subagent() {
            options.settings.extra_args.clear();
            options
                .disallowed_tools
                .extend(["Agent".into(), "Task".into()]);
            if self.read_only_child() {
                options.strip_user_extra_args = true;
                options.system_prompt_append.get_or_insert_default().push_str("\nUse file reading and search tools only. Shell commands are unavailable, including directory listing commands. If a path is missing, report that limitation.");
                options.builtin_tools =
                    Some(["Read", "Grep", "Glob", "LS"].map(String::from).to_vec());
                options.mcp_tools.retain(|spec| spec.read_only);
            }
        }
        options
    }
    pub(in crate::model::session) fn after_agent_event(
        &mut self,
        is_ready: bool,
        cx: &mut Context<Self>,
    ) {
        self.pin_read_only_mode();
        if is_ready {
            self.handle_ready_title(cx);
        }
    }

    pub(in crate::model::session) fn handle_ready_title(&mut self, cx: &mut Context<Self>) {
        let native_rename = self.factory.capabilities().rename_session;
        let session_id = self.model.info.session_id.as_deref();
        match self.titles.on_ready(native_rename, session_id) {
            ReadyTitleAction::SendNative(title) => {
                if let Some(conn) = &self.connection
                    && matches!(
                        conn.rename(&title),
                        Err(flux_agent::AgentError::Unsupported(_))
                    )
                {
                    self.apply_custom_title(title, cx);
                }
            }
            ReadyTitleAction::PersistCustom { id, title } => {
                crate::history::save_session_title(self.agent_id().as_str(), &id, &title);
            }
            ReadyTitleAction::None => {}
        }
    }
}
