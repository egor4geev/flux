use std::path::PathBuf;
use std::time::{Duration, Instant};

use flux_agent::UserInput;
use gpui::prelude::*;
use gpui::{
    AnyElement, App, Context, Entity, EventEmitter, FocusHandle, Focusable, Render, Window, div,
};

use crate::agent_view;
use crate::api::AgentChatEvent;
use crate::cards::{self, CardsState};
use crate::composer::{ChooseAgent, Composer, Returned, follow_block};
use crate::progress::{
    self, ActionCallback, AnswerCallback, BoardCallback, BoardHint, ProgressBarState,
    ProgressOverride, ProgressQuestion, StepCallback, StepState,
};
use crate::search::{self, SearchSlide};
use crate::session::{AgentSession, SessionEvent};
use crate::transcript::{self, TranscriptState};
use crate::ui::chat::{
    AgentChat, TICK, frame, next_tick, over_scenery, render_loading, scenery, without_entries,
};
use flux_base::DraggedEntry;
use flux_base::region_guard::{self, Refusal};
use flux_base::theme::Theme;
use flux_editor::DraggedEditorTab;

impl EventEmitter<AgentChatEvent> for AgentChat {}

impl AgentChat {
    pub fn new(session: Entity<AgentSession>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let composer = cx.new(|cx| Composer::new(session.clone(), window, cx));
        let replies = cx.subscribe_in(&composer, window, Self::on_composer_event);
        let subscriptions = vec![
            replies,
            cx.subscribe_in(&session, window, Self::on_session_event),
        ];
        // The chat's tab is a cached view: the notes of the conversation follow the country check
        // by themselves (part «Флаг страны»).
        let mut subscriptions = subscriptions;
        let mut region_refusal = None;
        let session_agent_id = session.read(cx).agent_id().clone();
        follow_block(
            &mut region_refusal,
            &region_guard::verdict_for(session_agent_id.as_str(), cx),
        );
        if let Some(guard) = region_guard::global(cx) {
            subscriptions.push(cx.observe(&guard, move |this: &mut Self, _, cx| {
                let agent_id = this.session.read(cx).agent_id().clone();
                follow_block(
                    &mut this.region_refusal,
                    &region_guard::verdict_for(agent_id.as_str(), cx),
                );
                cx.notify();
            }));
        }
        // A draft offers the connected agents: they change when an agent is found or signs in.
        subscriptions.push(cx.observe_global::<crate::ReadyAgents>(|_, cx| cx.notify()));
        subscriptions.push(cx.on_release(|chat: &mut Self, cx| {
            chat.release_transcript_images(cx);
        }));
        // A saved session back without a process (draft tabs start lazily on the first message).
        // An automation's session is only looked at: showing it never starts a process.
        let view_only = session.read(cx).is_flow_view_only();
        let start_in_sight = {
            let session = session.read(cx);
            !view_only
                && !session.is_started()
                && !session.model().is_draft()
                && session.session_id().is_some()
        };
        let mut chat = Self {
            store: None,
            session,
            start_in_sight,
            view_only,
            transcript: TranscriptState::new(cx.weak_entity()),
            cards: CardsState::default(),
            progress: ProgressBarState::default(),
            board: flux_board::BoardViewState::default(),
            annotation_input: None,
            composer,
            agent_composer: None,
            focus_handle: cx.focus_handle(),
            agents: Vec::new(),
            search: None,
            search_slide: SearchSlide::default(),
            ticker: None,
            region_refusal,
            sight_watch: None,
            #[cfg(feature = "scenario")]
            loading_since: None,
            _subscriptions: subscriptions,
        };
        chat.cards.chat = chat.board.chat_bounds_cell();
        chat.init_board_chat(cx);
        chat.note_decisions(cx);
        chat
    }

    fn on_session_event(
        &mut self,
        session: &Entity<AgentSession>,
        event: &SessionEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.invalidate_transcripts();
        self.update_ticker(cx);
        self.watch_sight(cx);
        let agent_id = session.read(cx).agent_id().clone();
        follow_block(
            &mut self.region_refusal,
            &region_guard::verdict_for(agent_id.as_str(), cx),
        );
        if let SessionEvent::PendingRemoved(_) = event {
            self.note_decisions(cx);
        }
        match event {
            // A question takes only a keyboard nobody types with: the ↵ meant for a message, a file,
            // the terminal or a search would answer it. Not in a subagent's view: the questions
            // aren't drawn there.
            SessionEvent::PendingAdded(_)
                if self.agents.is_empty() && self.keyboard_is_idle(window, cx) =>
            {
                cards::take_focus(&mut self.cards, session.read(cx).model(), window)
            }
            // The last one answered: back to the message field.
            SessionEvent::PendingRemoved(_)
                if session.read(cx).model().pending.is_empty()
                    && cards::has_focus(&self.cards, window) =>
            {
                self.focus_composer(window, cx)
            }
            SessionEvent::Unsent(inputs) => self.put_back(inputs, cx),
            _ => {}
        }
        cx.notify();
    }

    /// An answer given in the console or from a phone is told of here as one given on the card.
    fn note_decisions(&mut self, cx: &App) {
        let decided = self.session.read(cx).decisions();
        let decided = decided.iter().map(|(step, it)| (step.clone(), it.clone()));
        self.transcript.decisions.extend(decided);
    }

    pub fn session(&self) -> &Entity<AgentSession> {
        &self.session
    }

    /// While the conversation is in memory, looks every few minutes whether a window draws the
    /// chat: out of sight for [`crate::session::UNLOAD_AFTER`], the conversation goes
    /// from memory if nothing needs it (release 0.9.0, «lazy chats»). One timer per chat.
    fn watch_sight(&mut self, cx: &mut Context<Self>) {
        if self.sight_watch.is_some() || !self.session.read(cx).has_history() {
            return;
        }
        let after = crate::session::unload_after();
        let every = (after / 6).clamp(Duration::from_secs(1), Duration::from_secs(300));
        let chat = cx.entity_id();
        self.sight_watch = Some(cx.spawn(async move |this, cx| {
            let mut hidden_since: Option<std::time::Instant> = None;
            loop {
                cx.background_executor().timer(every).await;
                let go_on = this.update(cx, |this, cx| {
                    if !this.session.read(cx).has_history() {
                        this.sight_watch = None;
                        return false;
                    }
                    if cx.entity_drawn(chat) {
                        hidden_since = None;
                        return true;
                    }
                    let since = *hidden_since.get_or_insert_with(std::time::Instant::now);
                    !(since.elapsed() >= after && this.unload(cx))
                });
                if !matches!(go_on, Ok(true)) {
                    break;
                }
            }
        }));
    }

    /// Lets the conversation go from memory with what the transcript's views made of it (rows,
    /// heights, parsed texts, thumbnails); the view's place stays for the next read. Not while a
    /// subagent's view or the search is open (they point into the conversation).
    fn unload(&mut self, cx: &mut Context<Self>) -> bool {
        if !self.agents.is_empty() || self.search.is_some() {
            return false;
        }
        let place = self.transcript.kept_place();
        if !self.session.update(cx, |session, cx| session.unload(cx)) {
            return false;
        }
        self.release_transcript_images(cx);
        self.transcript = TranscriptState::new(cx.weak_entity());
        self.transcript.return_to(place);
        self.sight_watch = None;
        cx.notify();
        true
    }

    pub fn composer(&self) -> &Entity<Composer> {
        &self.composer
    }

    /// Pushes explicit progress data (steps, status, actions) into the strip above the composer.
    pub fn set_progress(&mut self, next: ProgressOverride, fresh: bool, cx: &mut Context<Self>) {
        self.progress.set_progress(next, fresh);
        self.session.update(cx, |s, cx| {
            s.save_progress(self.progress.model.override_data.as_ref(), cx)
        });
        cx.notify();
    }

    /// Updates a single named step in the progress strip.
    pub fn update_progress_step(
        &mut self,
        name: &str,
        state: Option<StepState>,
        note: Option<Option<String>>,
        cx: &mut Context<Self>,
    ) {
        self.progress.update_step(name, state, note);
        self.session.update(cx, |s, cx| {
            s.save_progress(self.progress.model.override_data.as_ref(), cx)
        });
        cx.notify();
    }

    /// Sets or clears a board/MCP question in the progress strip.
    pub fn set_progress_question(
        &mut self,
        question: Option<ProgressQuestion>,
        cx: &mut Context<Self>,
    ) {
        self.progress.set_question(question);
        cx.notify();
    }

    /// Clears explicit progress data from the strip.
    pub fn clear_progress(&mut self, cx: &mut Context<Self>) {
        self.progress.clear_progress();
        self.session.update(cx, |s, cx| {
            s.save_progress(self.progress.model.override_data.as_ref(), cx)
        });
        cx.notify();
    }

    /// Syncs board placement and unread news into the progress strip from a [`flux_board::Deck`].
    pub fn sync_board_deck(&mut self, deck: &flux_board::Deck, cx: &mut Context<Self>) {
        self.progress.sync_deck(deck);
        cx.notify();
    }

    /// Sets explicit board hint state on the progress strip (used when no [`flux_board::Deck`] is
    /// mounted yet or in tests).
    pub fn set_board_hint(&mut self, board: BoardHint, cx: &mut Context<Self>) {
        self.progress.set_board_hint(board);
        cx.notify();
    }

    /// Connects callbacks for returning to a hidden board and leaving full-screen board placement.
    pub fn set_board_callbacks(
        &mut self,
        on_show_board: Option<BoardCallback>,
        on_return_to_chat: Option<BoardCallback>,
    ) {
        self.progress
            .set_board_callbacks(on_show_board, on_return_to_chat);
    }

    /// Connects callbacks for answering board/MCP questions, custom strip actions, and step clicks.
    pub fn set_progress_callbacks(
        &mut self,
        on_answer: Option<AnswerCallback>,
        on_action: Option<ActionCallback>,
        on_step: Option<StepCallback>,
    ) {
        self.progress.set_answer_callback(on_answer);
        self.progress.set_action_callback(on_action);
        self.progress.set_step_callback(on_step);
    }

    /// Renders cards and the docked progress strip from one shared view of the session so tasks and
    /// simple single-select questions never duplicate across the two.
    fn render_cards_and_progress(
        &mut self,
        session: &Entity<AgentSession>,
        light: &flux_agent::Session,
        in_agent: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> (Option<AnyElement>, Option<AnyElement>) {
        if in_agent {
            self.composer
                .update(cx, |composer, _| composer.set_docked_above(false));
            return (None, None);
        }
        if self.progress.model.override_data.is_none()
            && !self.view_only
            && let Some(data) = session.read(cx).progress_report()
        {
            self.progress.model.override_data = Some(data.clone());
        }
        let agent_name = session.read(cx).descriptor().name.clone();
        let snapshot = if self.view_only {
            progress::ProgressSnapshot::default()
        } else {
            let session_ref = session.read(cx);
            let cards = &self.cards;
            progress::derive_snapshot(
                session_ref.model(),
                &agent_name,
                &self.progress.model,
                self.progress.board,
                &|id| crate::ui::cards::question_step(cards, id),
                Instant::now(),
            )
        };
        let in_strip = snapshot.strip_owns_pending_id.as_deref();
        // In a narrow strip the answers wait behind «Reply».
        let fits =
            self.progress.is_narrow() || progress::question_fits(&self.progress, &snapshot, window);
        self.progress.follow_question(in_strip, fits);
        let mut cards_model = light.clone();
        // Tasks live in the progress strip when the composer is shown.
        if !self.view_only {
            cards_model.tasks.clear();
        }
        let cards = cards::render(&mut self.cards, session, &cards_model, in_strip, window, cx);
        let strip = progress::render(self, &snapshot, window, cx);
        let strip = strip.filter(|_| !self.cards.crowded);
        let docked = strip.is_some() && !snapshot.full_board;
        self.composer
            .update(cx, |composer, _| composer.set_docked_above(docked));
        (cards, strip)
    }

    /// Drops every decoded thumbnail and board snapshot from gpui's GPU sprite atlas.
    pub(crate) fn release_transcript_images(&mut self, cx: &mut App) {
        self.transcript.release_images(cx);
        self.board.release_images(cx);
        for agent in &mut self.agents {
            agent.transcript.release_images(cx);
        }
    }

    /// The block of the country check in force (part «Флаг страны»), as the conversation shows it.
    pub(crate) fn region_refusal(&self) -> Option<&Refusal> {
        self.region_refusal.as_ref()
    }

    /// Focus to the message field.
    pub fn focus_composer(&self, window: &mut Window, cx: &App) {
        self.composer.read(cx).focus(window, cx);
    }

    /// Puts a mention or a prepared request into the message (⌥⌘K, "Fix with Claude").
    pub fn insert(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.composer
            .update(cx, |composer, cx| composer.insert(text, window, cx));
    }

    /// A plugin's text for the message (API 0.12): at the end of the field, a blank line after what
    /// is typed.
    pub fn add_to_draft(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.composer
            .update(cx, |composer, cx| composer.add_to_draft(text, window, cx));
    }

    /// Messages the country check sent back: into the field in sight (a subagent's own, when its
    /// view is open), each as its field remembers it was written.
    fn put_back(&mut self, inputs: &[UserInput], cx: &mut Context<Self>) {
        let fields: Vec<Entity<Composer>> = std::iter::once(self.composer.clone())
            .chain(self.agent_composer.clone())
            .collect();
        let returned = inputs
            .iter()
            .map(|input| {
                fields
                    .iter()
                    .find_map(|field| field.update(cx, |field, _| field.recall(input)))
                    .unwrap_or_else(|| Returned::of(input))
            })
            .collect();
        let in_sight = match &self.agent_composer {
            Some(field) if !self.agents.is_empty() => field.clone(),
            _ => self.composer.clone(),
        };
        in_sight.update(cx, |field, cx| field.put_back(returned, cx));
    }

    /// Files and folders dropped on the chat: mentions in the message, the field focused.
    fn drop_mentions(&mut self, paths: Vec<PathBuf>, window: &mut Window, cx: &mut Context<Self>) {
        let root = self.session.read(cx).model().info.cwd.clone();
        let mentions: Vec<String> = paths
            .iter()
            .map(|path| crate::actions::path_mention(path, Some(&root)))
            .collect();
        if mentions.is_empty() {
            return;
        }
        self.insert(&(mentions.join(" ") + " "), window, cx);
        self.focus_composer(window, cx);
    }

    /// Says how long the chat took from the first frame to its conversation.
    #[cfg(feature = "scenario")]
    fn note_loading(&mut self, loading: bool) {
        match (loading, self.loading_since) {
            (true, None) => self.loading_since = Some(std::time::Instant::now()),
            (false, Some(since)) => {
                self.loading_since = None;
                eprintln!(
                    "flux: scenario: chat shown → drawn in {} ms",
                    since.elapsed().as_millis()
                );
            }
            _ => {}
        }
    }

    pub fn contains_focus(&self, window: &Window, cx: &App) -> bool {
        self.focus_handle.contains_focused(window, cx)
    }

    /// The keyboard is in the conversation itself or in its empty message field.
    fn keyboard_is_idle(&self, window: &Window, cx: &App) -> bool {
        let composer = self.composer.read(cx);
        composer.is_empty(cx)
            && (composer.focus_handle(cx).is_focused(window)
                || self.focus_handle.is_focused(window))
    }

    /// Starts the clock while Claude works, stops it when it doesn't.
    pub(in crate::ui::chat) fn update_ticker(&mut self, cx: &mut Context<Self>) {
        let working = self.session.read(cx).model().is_working();
        if !working {
            self.ticker = None;
            return;
        }
        if self.ticker.is_some() {
            return;
        }
        self.ticker = Some(cx.spawn(async move |chat, cx| {
            loop {
                let wait = chat
                    .read_with(cx, |chat, cx| {
                        next_tick(&chat.session.read(cx).model().status)
                    })
                    .unwrap_or(TICK);
                cx.background_executor().timer(wait).await;
                let working = chat.update(cx, |chat, cx| {
                    cx.notify();
                    chat.session.read(cx).model().is_working()
                });
                if !matches!(working, Ok(true)) {
                    break;
                }
            }
        }));
    }
}

impl Focusable for AgentChat {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.composer.focus_handle(cx)
    }
}

impl Render for AgentChat {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ui = Theme::ui(cx);
        if std::mem::take(&mut self.start_in_sight) {
            let session = self.session.clone();
            cx.defer(move |cx| session.update(cx, |session, cx| session.ensure_started(cx)));
        }
        // In sight: the conversation is read (a restored chat, one let go while out of sight).
        self.session.read(cx).note_drawn();
        if self.session.read(cx).has_history() {
            self.watch_sight(cx);
        } else {
            let session = self.session.clone();
            cx.defer(move |cx| session.update(cx, |session, cx| session.ensure_loaded(cx)));
        }
        let loading = {
            let session = self.session.read(cx);
            session.is_loading() && session.model().entries.is_empty()
        };
        #[cfg(feature = "scenario")]
        self.note_loading(loading);
        self.sync_reply(cx);
        self.refresh_search(cx);
        let session = self.session.clone();
        transcript::sync(self.shown_transcript_mut(), &session, cx);
        let is_draft = session.read(cx).is_draft();
        let in_agent = !self.agents.is_empty();
        let transcript = if loading {
            render_loading(ui)
        } else if is_draft && !in_agent {
            self.render_greeting(cx)
        } else {
            transcript::render(self, window, cx)
        };
        let scenery = scenery(is_draft && !in_agent, window, cx);
        let search_bar = search::render_bar(self, window, cx);
        // A subagent in sight: its card on top, no cards of the session, its own field.
        let field = if self.view_only {
            None
        } else if in_agent {
            self.sync_agent_composer(window, cx)
        } else {
            Some(self.composer.clone())
        };
        self.sync_board_state(window, cx);
        let light = without_entries(session.read(cx).model());
        let (cards, strip) = self.render_cards_and_progress(&session, &light, in_agent, window, cx);
        // Files dragged from the tree or a tab, or from the Finder onto the conversation: mentions
        // in the message (the field takes the Finder's itself, pictures as pictures).
        let drop_style = move |style: gpui::StyleRefinement| style.bg(ui.drop_target);
        let root = crate::turns::scenario_actions(div(), cx)
            .key_context(if in_agent || session.read(cx).is_subagent() {
                "ClaudeChat ClaudeAgentView"
            } else {
                "ClaudeChat"
            })
            .track_focus(&self.focus_handle)
            .relative()
            .size_full()
            .text_color(ui.foreground)
            .drag_over::<DraggedEntry>(move |style, _, _, _| drop_style(style))
            .drag_over::<DraggedEditorTab>(move |style, _, _, _| drop_style(style))
            .drag_over::<gpui::ExternalPaths>(move |style, _, _, _| drop_style(style))
            .on_drop(cx.listener(|this, dragged: &DraggedEntry, window, cx| {
                let path = dragged.path.clone();
                this.drop_mentions(vec![path], window, cx)
            }))
            .on_drop(cx.listener(|this, dragged: &DraggedEditorTab, window, cx| {
                let path = dragged
                    .editor
                    .read(cx)
                    .document()
                    .path()
                    .map(|path| path.to_path_buf());
                this.drop_mentions(path.into_iter().collect(), window, cx)
            }))
            .on_drop(
                cx.listener(|this, paths: &gpui::ExternalPaths, window, cx| {
                    this.composer
                        .update(cx, |composer, cx| composer.drop_paths(paths, window, cx))
                }),
            )
            .on_action(
                cx.listener(|this, _: &agent_view::Back, window, cx| this.agent_back(window, cx)),
            )
            .on_action(cx.listener(|this, _: &agent_view::OpenLatest, window, cx| {
                this.open_latest_agent(window, cx)
            }))
            .on_action(cx.listener(|_, action: &ChooseAgent, _, cx| {
                cx.emit(AgentChatEvent::SwitchAgent(action.agent_id.to_string()));
            }));
        let root = self.with_board_handlers(
            transcript::typing_actions(crate::ui::selection::actions(root, cx), cx),
            cx,
        );
        // The cards and the field keep to the conversation's column.
        let body = frame()
            .children(self.render_header(cx))
            .children(self.render_foreign_text(window, cx))
            .children(search_bar)
            .child(over_scenery(scenery, transcript))
            .children(cards.map(|cards| transcript::column(cards).flex_none()));
        let content = self.compose_chat_with_board(in_agent, body, strip, field, cx);
        search::actions(root, cx).child(content)
    }
}
