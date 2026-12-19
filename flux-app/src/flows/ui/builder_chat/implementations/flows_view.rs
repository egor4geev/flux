use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use flux_agent::{EntryKind, ModeRole, SessionStartOptions, UserInput, find_mode_by_role};
use flux_flow::{Flow, FlowId};
use gpui::{App, AppContext as _, Context, Focusable as _, Window};

use crate::agents::chat::ClaudeChat;
use crate::agents::session::{ClaudeSession, FlowSessionPolicy, HiddenContext, SessionEvent};
use crate::flows::ui::builder_chat::{
    BuilderChat, BuilderLink, StepChat, agent_short_name, builder_dir, builder_effort,
    builder_factory, flow_json, hidden_context, short_reason, trn_blocks,
};
use crate::flows::ui::editor::FlowsView;
use crate::flows::view::ai_builder::{
    AiBuilderMode, build_builder_system_prompt, collect_agent_model_choices,
    collect_available_catalog_summary, extract_flow_block, parse_and_sanitize_ai_flow,
};
use crate::i18n::{tr, trf};

/// How long an idle builder process lives (like a flow's session).
const IDLE_CLOSE: Duration = Duration::from_secs(10 * 60);

/// How many times in a row Flux sends the agent what was wrong with its workflow by itself.
const MAX_AUTO_RETRIES: u8 = 2;

impl FlowsView {
    /// The builder chat shown for the selected workflow (or the new workflow's chat).
    pub(in crate::flows::ui) fn visible_builder(&self) -> Option<&BuilderChat> {
        if self.builder_show_new {
            return self.builder_new.as_ref();
        }
        self.selected_flow
            .as_ref()
            .and_then(|id| self.builder_chats.get(id))
    }

    /// The builder panel is in sight (the Inspector takes its place while open).
    pub(in crate::flows::ui) fn builder_visible(&self) -> bool {
        self.ai_builder_open && !self.inspector_open
    }

    /// Whether the keyboard is in the builder's chat.
    pub(in crate::flows::ui) fn builder_has_focus(&self, window: &Window, cx: &App) -> bool {
        self.visible_builder()
            .is_some_and(|b| b.chat.read(cx).contains_focus(window, cx))
    }

    /// Starts a builder chat with `instruction` as its first message. Deferred to its own update:
    /// the session looks up the window's plugins.
    pub(in crate::flows::ui) fn start_builder_chat(
        &mut self,
        instruction: String,
        mode: AiBuilderMode,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(factory) = builder_factory(cx) else {
            self.ai_builder_error =
                Some(tr("Enable an agent in Settings → Agents first.").to_string());
            cx.notify();
            return;
        };
        let agent_id = factory.descriptor().id.as_str().to_string();
        let agent_name = agent_short_name(&factory);
        // An empty workflow is filled in rather than left beside a new one.
        let base_flow = self
            .current_flow(cx)
            .filter(|flow| mode == AiBuilderMode::EditCurrent || flow.nodes.is_empty());
        let mode = if base_flow.is_some() {
            AiBuilderMode::EditCurrent
        } else {
            AiBuilderMode::CreateNew
        };

        let private = base_flow.as_ref().is_some_and(|flow| flow.private);
        let enabled_agents: Vec<String> = crate::base::agent_registry::enabled_factories(cx)
            .into_iter()
            .filter(|f| !private || f.supports_private_sessions())
            .map(|f| f.descriptor().id.as_str().to_string())
            .collect();
        let agent_models = collect_agent_model_choices(&enabled_agents, cx);
        let system_prompt = build_builder_system_prompt(
            mode,
            base_flow.as_ref(),
            &collect_available_catalog_summary(cx),
            &enabled_agents,
            &agent_models,
            &self.project_groups(cx),
            self.project_root.as_deref(),
        );

        let policy = FlowSessionPolicy {
            private: false,
            grants: Default::default(),
            read_only: true,
            tainted: false,
            allow_workspace_tools: false,
            origin_plugin_id: None,
            origin_target: None,
            worktree_root: None,
            allow_git_push: false,
            protected_branches: Vec::new(),
        };
        let mut settings = crate::base::agent_registry::agent_settings(&agent_id, cx);
        settings.extra_args.clear();
        let (builtin_tools, disallowed_tools) = policy.cli_tool_restrictions();
        let mode_id =
            find_mode_by_role(&factory.default_modes(), ModeRole::Default).map(|m| m.id.clone());
        let effort = builder_effort(&agent_id, settings.model.as_deref(), cx);
        let options = SessionStartOptions {
            cwd: builder_dir(),
            // The agent's own model from Settings → Agents, thinking at «High»; the chat's chips
            // change them.
            model: settings.model.clone(),
            effort,
            // No memories of its own, no claude.ai connectors: only the catalog's plugins.
            extra_env: crate::flows::service::FLOW_SESSION_ENV
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .to_vec(),
            mode: mode_id,
            settings,
            strip_user_extra_args: true,
            builtin_tools,
            disallowed_tools,
            system_prompt_append: Some(system_prompt),
            ..SessionStartOptions::default()
        };

        let link = Rc::new(RefCell::new(BuilderLink {
            flow_id: base_flow.as_ref().map(|f| f.id.clone()),
            agent_knows: base_flow.as_ref().and_then(flow_json),
        }));
        let hidden: HiddenContext = {
            let link = Rc::clone(&link);
            Rc::new(move |cx: &App| hidden_context(&link, cx))
        };
        let plugins = crate::flows::service::find_plugin_store_for_cwd(
            self.project_root.as_deref().unwrap_or(&builder_dir()),
            cx,
        );
        let session =
            cx.new(|cx| ClaudeSession::new_builder(factory, options, plugins, policy, hidden, cx));
        let chat = cx.new(|cx| ClaudeChat::new(session.clone(), window, cx));
        let session_id = session.entity_id();
        let subscriptions = vec![cx.subscribe(&session, move |this, _, event, cx| {
            this.on_builder_session_event(session_id, event, cx);
        })];
        let builder = BuilderChat {
            chat: chat.clone(),
            session: session.clone(),
            agent_name,
            link,
            agent_models,
            handled_upto: None,
            auto_retries: 0,
            idle_close: None,
            _subscriptions: subscriptions,
        };
        match base_flow {
            Some(flow) => {
                if let Some(old) = self.builder_chats.insert(flow.id.clone(), builder) {
                    old.end(cx);
                }
                self.builder_show_new = false;
            }
            None => {
                if let Some(old) = self.builder_new.replace(builder) {
                    old.end(cx);
                }
                self.builder_show_new = true;
            }
        }
        self.ai_builder_error = None;
        self.ai_builder_input
            .update(cx, |input, cx| input.set_text("", cx));
        session.update(cx, |s, cx| {
            s.send(
                UserInput {
                    text: instruction,
                    images: Vec::new(),
                    priority: None,
                },
                cx,
            )
        });
        chat.read(cx).focus_composer(window, cx);
        cx.notify();
    }

    /// Finds the builder chat of a session: a workflow's, or the new workflow's.
    fn builder_for_session(&mut self, session: gpui::EntityId) -> Option<&mut BuilderChat> {
        if self
            .builder_new
            .as_ref()
            .is_some_and(|b| b.session.entity_id() == session)
        {
            return self.builder_new.as_mut();
        }
        self.builder_chats
            .values_mut()
            .find(|b| b.session.entity_id() == session)
    }

    fn on_builder_session_event(
        &mut self,
        session: gpui::EntityId,
        event: &SessionEvent,
        cx: &mut Context<Self>,
    ) {
        match event {
            SessionEvent::TurnFinished { .. } => self.take_builder_proposal(session, cx),
            SessionEvent::Idle => {
                let Some(builder) = self.builder_for_session(session) else {
                    return;
                };
                let weak = builder.session.downgrade();
                builder.idle_close = Some(cx.spawn(async move |_, cx| {
                    cx.background_executor().timer(IDLE_CLOSE).await;
                    let _ = weak.update(cx, |s, _| {
                        if !s.model().is_working() {
                            s.shutdown();
                        }
                    });
                }));
            }
            SessionEvent::Status => {
                if let Some(builder) = self.builder_for_session(session)
                    && builder.session.read(cx).model().is_working()
                {
                    builder.idle_close = None;
                }
            }
            _ => {}
        }
    }

    /// After a turn: the last ```flux-flow block of the agent's new messages goes to the canvas,
    /// or what was wrong with it goes back to the agent.
    fn take_builder_proposal(&mut self, session: gpui::EntityId, cx: &mut Context<Self>) {
        let existing_ids: Vec<FlowId> = self
            .model(cx)
            .map(|m| {
                m.read(cx)
                    .snapshot()
                    .flows
                    .iter()
                    .map(|f| f.id.clone())
                    .collect()
            })
            .unwrap_or_default();
        let snapshot_flows: Vec<Flow> = self
            .model(cx)
            .map(|m| m.read(cx).snapshot().flows.clone())
            .unwrap_or_default();
        let default_project = self.project_root.clone();
        let Some(builder) = self.builder_for_session(session) else {
            return;
        };
        let entries = &builder.session.read(cx).model().entries;
        let fresh: Vec<_> = entries
            .iter()
            .filter(|e| builder.handled_upto.is_none_or(|upto| e.id > upto))
            .collect();
        let Some(last) = fresh.last() else {
            return;
        };
        builder.handled_upto = Some(last.id);
        let block = fresh.iter().rev().find_map(|e| match &e.kind {
            EntryKind::Text { text, .. } => extract_flow_block(text).map(str::to_string),
            _ => None,
        });
        let Some(block) = block else {
            return;
        };
        let bound = builder.flow_id();
        let base = bound
            .as_ref()
            .and_then(|id| snapshot_flows.iter().find(|f| &f.id == id).cloned());
        let mode = if base.is_some() {
            AiBuilderMode::EditCurrent
        } else {
            AiBuilderMode::CreateNew
        };
        let parsed = parse_and_sanitize_ai_flow(
            &block,
            mode,
            base.as_ref(),
            &existing_ids,
            default_project.as_deref(),
            &builder.agent_models,
        );
        match parsed {
            Ok(flow) => {
                builder.auto_retries = 0;
                builder.link.borrow_mut().agent_knows = flow_json(&flow);
                let session = builder.session.clone();
                let note = self.apply_builder_flow(flow, mode, cx);
                session.update(cx, |s, cx| s.push_flux_note(note, false, cx));
            }
            Err(err) => {
                let reason = short_reason(&err);
                let retry = builder.auto_retries < MAX_AUTO_RETRIES;
                if retry {
                    builder.auto_retries += 1;
                }
                let session = builder.session.clone();
                session.update(cx, |s, cx| {
                    s.push_flux_note(trf("Couldn't apply: {0}", &[&reason]), true, cx);
                    if retry {
                        s.send_as(
                            UserInput {
                                text: tr("Fix the workflow's errors and send it again").to_string(),
                                images: Vec::new(),
                                priority: None,
                            },
                            format!(
                                "Flux could not apply your workflow: {err}\n\
                                 Fix exactly these problems and send the full corrected workflow \
                                 in a ```flux-flow block."
                            ),
                            cx,
                        );
                    }
                });
            }
        }
    }

    /// Puts a version on the canvas — the bound workflow as one undoable step, or a new
    /// workflow — selects it and fits the view. The note for the chat.
    fn apply_builder_flow(
        &mut self,
        flow: Flow,
        mode: AiBuilderMode,
        cx: &mut Context<Self>,
    ) -> String {
        let blocks = flow.nodes.len();
        let id = flow.id.clone();
        if mode == AiBuilderMode::EditCurrent {
            if self.selected_flow.as_ref() != Some(&id) {
                self.select_flow(id.clone(), cx);
            }
            let edited = flow.clone();
            let changed = self.mutate_current_flow(cx, move |current| {
                *current = edited;
                true
            });
            self.selected_node = None;
            self.inspector_open = false;
            self.load_flow_header(&flow, cx);
            self.fit_view(cx);
            if changed {
                trn_blocks(blocks)
            } else {
                tr("The workflow is already like this").to_string()
            }
        } else {
            let name = flow.name.clone();
            if let Some(model) = self.model(cx) {
                model.update(cx, |m, cx| m.save_flow(flow, cx));
            }
            // The new workflow's chat is its own from now on.
            if let Some(builder) = self.builder_new.take() {
                builder.link.borrow_mut().flow_id = Some(id.clone());
                if let Some(old) = self.builder_chats.insert(id.clone(), builder) {
                    old.end(cx);
                }
            }
            self.builder_show_new = false;
            self.select_flow(id, cx);
            self.fit_view(cx);
            trf("Created the workflow «{0}»", &[&name])
        }
    }

    /// Ends the chats of workflows that are gone.
    pub(in crate::flows::ui) fn prune_builder_chats(&mut self, cx: &mut Context<Self>) {
        if self.builder_chats.is_empty() {
            return;
        }
        let Some(model) = self.model(cx) else {
            return;
        };
        let alive: std::collections::HashSet<FlowId> = model
            .read(cx)
            .snapshot()
            .flows
            .iter()
            .map(|f| f.id.clone())
            .collect();
        let gone: Vec<FlowId> = self
            .builder_chats
            .keys()
            .filter(|id| !alive.contains(*id))
            .cloned()
            .collect();
        for id in gone {
            if let Some(builder) = self.builder_chats.remove(&id) {
                builder.end(cx);
            }
        }
    }

    /// «New chat»: the shown chat ends; the empty state starts another.
    pub(in crate::flows::ui) fn restart_builder_chat(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let ended = if self.builder_show_new {
            self.builder_new.take()
        } else {
            self.selected_flow
                .clone()
                .and_then(|id| self.builder_chats.remove(&id))
        };
        if let Some(builder) = ended {
            builder.end(cx);
        }
        self.builder_show_new = false;
        self.ai_builder_error = None;
        let has_nodes = self.current_flow(cx).is_some_and(|f| !f.nodes.is_empty());
        self.ai_builder_mode = if has_nodes {
            AiBuilderMode::EditCurrent
        } else {
            AiBuilderMode::CreateNew
        };
        let handle = self.ai_builder_input.focus_handle(cx);
        window.focus(&handle);
        cx.notify();
    }
}

impl FlowsView {
    /// «Chat ↗» of an agent step: its conversation in the builder's panel, live while the step
    /// runs, read from the agent's history after; Automations stay open.
    pub(in crate::flows::ui) fn open_step_chat(
        &mut self,
        flow_id: &flux_flow::FlowId,
        step: flux_flow::AgentStepSession,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let title = self
            .model(cx)
            .and_then(|model| {
                let model = model.read(cx);
                let flow = model.snapshot().flows.iter().find(|f| &f.id == flow_id)?;
                let node = flow.nodes.iter().find(|n| n.id == step.node_id)?;
                Some(node.title.clone())
            })
            .unwrap_or_default();
        let agent = crate::base::agent_registry::display_name(step.agent_id.as_str(), cx);
        let chat = crate::flows::service::step_session(&step, cx)
            .map(|session| cx.new(|cx| ClaudeChat::new(session, window, cx)));
        if self.inspector_open {
            self.close_inspector_commit(cx);
        }
        self.picker_open = false;
        let builder_was_open = self
            .step_chat
            .as_ref()
            .map_or(self.ai_builder_open, |open| open.builder_was_open);
        self.step_chat = Some(StepChat {
            chat,
            title,
            agent,
            builder_was_open,
        });
        self.ai_builder_open = true;
        cx.notify();
    }

    /// Closes the step's chat: the builder comes back if it was in sight.
    pub(in crate::flows::ui) fn close_step_chat(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(open) = self.step_chat.take() else {
            return;
        };
        self.ai_builder_open = open.builder_was_open;
        window.focus(&self.focus_handle);
        cx.notify();
    }
}
