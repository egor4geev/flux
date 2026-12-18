//! The chat of one Claude session: the conversation, the questions for the user and the task list,
//! the message field. It lives in an editor tab; closing the tab drops the view, not the session
//! (part «Пульт Claude»).
//!
//! A resumed session (the history, Flux restarting) shows "Loading…" while its transcript is read
//! and starts its process the first time its chat is drawn — in sight — not before.
//!
//! Part «Флаг страны»: the chat follows the country check itself (the banner of its field, the notes
//! of its conversation), and messages the check sends back go into the field in sight.

use std::path::PathBuf;
use std::time::Duration;

use gpui::{
    App, Context, Entity, EventEmitter, FocusHandle, Focusable, Render, Subscription, Task, Window,
    div, prelude::*, px,
};

use flux_agent::{Session, Status, UserInput};

use crate::claude_agent_view::{self, AgentView};
use crate::claude_cards::{self, CardsState};
use crate::claude_composer::{ChooseAgent, Composer, Returned, follow_block};
use crate::claude_search::{self, ChatSearch, SearchSlide};
use crate::claude_session::{ClaudeSession, SessionEvent};
use crate::claude_transcript::{self, TranscriptState};
use crate::i18n::{tr, trf};
use crate::motion::Appear;
use crate::project::file_tree;
use crate::region_guard::{self, Refusal, Verdict};
use crate::theme::{self, Theme, UiColors};
use crate::ui::{self, RADIUS_MD, RADIUS_SM};

/// Long session titles are shortened in the middle in a dragged tab's label.
const DRAG_LABEL_MAX_CHARS: usize = 24;

/// A session's editor tab being dragged along the tabs: also the label next to the pointer.
#[derive(Clone)]
pub struct DraggedClaudeChat {
    pub chat: Entity<ClaudeChat>,
    pub title: gpui::SharedString,
}

impl Render for DraggedClaudeChat {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ui = Theme::ui(cx);
        let desc = self.chat.read(cx).session().read(cx).descriptor().clone();
        let label = div()
            .flex()
            .items_center()
            .gap_1p5()
            .h(px(28.))
            .pl_2()
            .pr_2p5()
            .rounded(px(RADIUS_MD))
            // Opaque: the label floats over the tabs, and their text must not show through.
            .bg(UiColors::tint(ui.elevated, 1.))
            .border_1()
            .border_color(ui.elevated_border)
            .shadow(ui::popover_shadow(ui))
            .font_family(theme::UI_FONT)
            .text_size(px(theme::TEXT_MD))
            .text_color(ui.foreground)
            .child(crate::icons::agent_brand_icon(&desc, 13., ui))
            .child(crate::claude::shorten(&self.title, DRAG_LABEL_MAX_CHARS));
        // Lifted off the tabs: it grows out of its middle as the drag starts (each drag is a new
        // view). Dropped, it is simply gone — the tab is already in its place.
        Appear::pop((0.5, 0.5)).apply(("claude-chat-drag", cx.entity_id().as_u64()), label)
    }
}

/// How often the line of what Claude does is redrawn while it works (its clock).
const TICK: Duration = Duration::from_secs(1);
/// The redraw comes this long after the clock's second turns, so it shows the new second.
const TICK_SLACK: Duration = Duration::from_millis(15);

/// What the chat asks of the window.
#[derive(Debug, Clone)]
pub enum ClaudeChatEvent {
    /// "Open Diff" on an edit card (the CLI's request id).
    OpenProposal(String),
    /// A file Claude read or changed, clicked in the conversation.
    OpenLocation(crate::workspace::Location),
    /// A picture of the conversation clicked: the picture popup with the pictures of its message,
    /// the `index`th in sight.
    PreviewImages {
        pictures: Vec<crate::media::image_view::ImageSource>,
        index: usize,
    },
    /// A generated or tool-returned image clicked: open directly in an `ImageView` editor tab.
    OpenImage(crate::media::image_view::ImageSource),
    /// A file compared with a text of Claude's edits (part 10.2: a turn's Review, an edit's Diff).
    OpenCompare {
        path: PathBuf,
        left: crate::editor::diff_view::DiffSide,
        right: crate::editor::diff_view::DiffSide,
    },
    /// What came of an action on the conversation (a rollback): the notification center, Agents
    /// group.
    Notify(crate::notifications::Notification),
    /// User picked a different agent on a pre-start draft session.
    SwitchAgent(String),
}

pub struct ClaudeChat {
    session: Entity<ClaudeSession>,
    pub(crate) transcript: TranscriptState,
    pub(crate) cards: CardsState,
    composer: Entity<Composer>,
    /// The field of a subagent's view (made the first time one is opened): its own draft, the
    /// message goes to Claude for the agent ([`crate::claude_composer::AgentTarget`]).
    pub(crate) agent_composer: Option<Entity<Composer>>,
    pub(crate) focus_handle: FocusHandle,
    /// Subagents in sight, one per level (`claude_agent_view`, part 10.2); empty — the session's
    /// conversation.
    pub(crate) agents: Vec<AgentView>,
    /// The search (⌘F) while its bar is open (`claude_search`, part 10.2).
    pub(crate) search: Option<ChatSearch>,
    /// The search bar sliding in and out.
    pub(crate) search_slide: SearchSlide,
    /// Redraws the chat each second while Claude works.
    ticker: Option<Task<()>>,
    /// A resumed session without a process: it starts when the chat is first drawn.
    start_in_sight: bool,
    /// An automation's session: read-only, so the chat has no message field.
    view_only: bool,
    /// Why the country check blocks Claude, kept while the country is checked again after the
    /// block: the last note of the block in the conversation is live meanwhile.
    region_refusal: Option<Refusal>,
    /// Watches, while the conversation is in memory, whether the chat is in sight: out of it
    /// for [`crate::claude_session::UNLOAD_AFTER`], the conversation goes ([`Self::unload`]).
    sight_watch: Option<Task<()>>,
    /// Since when the chat in sight shows "Loading…" (a scenario's timing of a read).
    #[cfg(feature = "scenario")]
    loading_since: Option<std::time::Instant>,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<ClaudeChatEvent> for ClaudeChat {}

impl ClaudeChat {
    pub fn new(
        session: Entity<ClaudeSession>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let composer = cx.new(|cx| Composer::new(session.clone(), window, cx));
        let subscriptions = vec![cx.subscribe_in(
            &session,
            window,
            |this: &mut Self, session, event: &SessionEvent, window, cx| {
                this.invalidate_transcripts();
                this.update_ticker(cx);
                this.watch_sight(cx);
                let agent_id = session.read(cx).agent_id().clone();
                follow_block(
                    &mut this.region_refusal,
                    &region_guard::verdict_for(agent_id.as_str(), cx),
                );
                match event {
                    // A question takes the keyboard, unless the user is typing a message. Not
                    // in a subagent's view: the questions aren't drawn there.
                    SessionEvent::PendingAdded(_)
                        if this.agents.is_empty() && this.composer.read(cx).is_empty(cx) =>
                    {
                        claude_cards::take_focus(&mut this.cards, session.read(cx).model(), window)
                    }
                    // The last one answered: back to the message field.
                    SessionEvent::PendingRemoved(_)
                        if session.read(cx).model().pending.is_empty()
                            && claude_cards::has_focus(&this.cards, window) =>
                    {
                        this.focus_composer(window, cx)
                    }
                    SessionEvent::Unsent(inputs) => this.put_back(inputs, cx),
                    _ => {}
                }
                cx.notify();
            },
        )];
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
        subscriptions.push(cx.observe_global::<crate::claude::ReadyAgents>(|_, cx| cx.notify()));
        // Free decoded transcript thumbnails from gpui's GPU sprite atlas when the chat closes.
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
            session,
            start_in_sight,
            view_only,
            transcript: TranscriptState::new(cx.weak_entity()),
            cards: CardsState::default(),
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
        chat.update_ticker(cx);
        chat
    }

    pub fn session(&self) -> &Entity<ClaudeSession> {
        &self.session
    }

    /// While the conversation is in memory, looks every few minutes whether a window draws the
    /// chat: out of sight for [`crate::claude_session::UNLOAD_AFTER`], the conversation goes
    /// from memory if nothing needs it (release 0.9.0, «lazy chats»). One timer per chat.
    fn watch_sight(&mut self, cx: &mut Context<Self>) {
        if self.sight_watch.is_some() || !self.session.read(cx).has_history() {
            return;
        }
        let after = crate::claude_session::unload_after();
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

    /// Drops every decoded thumbnail from gpui's GPU sprite atlas across main and subagent views.
    pub(crate) fn release_transcript_images(&mut self, cx: &mut App) {
        self.transcript.release_images(cx);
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
            .map(|path| crate::claude_actions::path_mention(path, Some(&root)))
            .collect();
        if mentions.is_empty() {
            return;
        }
        self.insert(&(mentions.join(" ") + " "), window, cx);
        self.focus_composer(window, cx);
    }

    /// Pre-start draft screen ("Choose an agent before starting", mockup `01b`). It offers only
    /// the connected agents (the author's call, 2026-12-03): none — to connect one; only the
    /// draft's own — no choice to make.
    fn render_draft(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let ui = Theme::ui(cx);
        let session = self.session.read(cx);
        let current_id = session.agent_id().as_str().to_string();
        let caps = *session.capabilities();
        let default_id = crate::agent_registry::default_factory(cx)
            .descriptor()
            .id
            .as_str()
            .to_string();
        let factories = crate::claude::connected_factories(cx);
        if factories.is_empty() {
            return render_no_agents(ui);
        }
        let alone =
            matches!(factories.as_slice(), [only] if only.descriptor().id.as_str() == current_id);

        let mut switcher = div()
            .p(px(4.))
            .rounded(px(ui::RADIUS_LG))
            .bg(ui.input_background)
            .border_1()
            .border_color(ui.island_border)
            .flex()
            .flex_wrap()
            .items_center()
            .justify_center()
            .gap(px(4.));

        for factory in &factories {
            let desc = factory.descriptor().clone();
            let id = desc.id.as_str().to_string();
            let selected = id == current_id;
            let is_default = id == default_id;
            let five_h = crate::claude::limits_for(&id, cx)
                .and_then(|l| l.five_hour)
                .map(|w| format!("{} {}%", tr("5h"), crate::claude::percent(w.utilization)));
            let id_for_click = id.clone();
            switcher = switcher.child(
                div()
                    .id(gpui::SharedString::from(format!("draft-agent-{id}")))
                    .h(px(34.))
                    .px(px(12.))
                    .rounded(px(RADIUS_MD))
                    .flex()
                    .items_center()
                    .gap_2()
                    .when(selected, |btn| {
                        btn.bg(ui.accent_soft)
                            .border_1()
                            .border_color(UiColors::tint(ui.accent, 0.45))
                            .text_color(ui.foreground)
                            .font_weight(gpui::FontWeight::MEDIUM)
                    })
                    // The draft's own agent isn't switched to again: that would reset its choices.
                    .when(!selected, |btn| {
                        btn.border_1()
                            .border_color(gpui::transparent_black())
                            .text_color(ui.text_muted)
                            .cursor_pointer()
                            .hover(move |s| s.bg(ui.hover))
                            .on_click(cx.listener(move |this, _: &gpui::ClickEvent, window, cx| {
                                cx.emit(ClaudeChatEvent::SwitchAgent(id_for_click.clone()));
                                this.focus_composer(window, cx);
                            }))
                    })
                    .child(crate::icons::agent_brand_icon(&desc, 14., ui))
                    .child(desc.name.clone())
                    .when(is_default, |btn| {
                        btn.child(
                            div()
                                .px(px(6.))
                                .py(px(1.))
                                .rounded(px(RADIUS_SM))
                                .bg(UiColors::tint(ui.accent, 0.2))
                                .text_size(px(theme::TEXT_XS))
                                .text_color(ui.accent_text)
                                .child(tr("Default")),
                        )
                    })
                    .children(five_h.map(|text| {
                        div()
                            .px(px(6.))
                            .py(px(1.))
                            .rounded(px(RADIUS_SM))
                            .bg(UiColors::tint(ui.foreground, 0.06))
                            .text_size(px(theme::TEXT_XS))
                            .text_color(ui.dim)
                            .child(text)
                    })),
            );
        }

        // Capability & region status chips for the currently chosen agent.
        let chip = |text: String, bg: gpui::Hsla, border: gpui::Hsla, fg: gpui::Hsla| {
            div()
                .px(px(9.))
                .py(px(4.))
                .rounded(px(RADIUS_SM))
                .bg(bg)
                .border_1()
                .border_color(border)
                .text_size(px(theme::TEXT_XS))
                .text_color(fg)
                .child(text)
        };
        let neutral_bg = UiColors::tint(ui.foreground, 0.05);
        let mut info_chips: Vec<gpui::AnyElement> = Vec::new();
        if crate::settings::agents(cx).flux_tools && caps.mcp_tools {
            info_chips.push(
                chip(
                    tr("Flux tools").to_string(),
                    neutral_bg,
                    ui.island_border,
                    ui.text_muted,
                )
                .into_any_element(),
            );
        }
        if caps.images || caps.context_usage {
            info_chips.push(
                chip(
                    tr("Images & context").to_string(),
                    neutral_bg,
                    ui.island_border,
                    ui.text_muted,
                )
                .into_any_element(),
            );
        }
        let verdict = region_guard::verdict_for(&current_id, cx);
        match &verdict {
            Verdict::Allowed(check) => {
                info_chips.push(
                    chip(
                        trf("Region {0} ✓", &[&check.location.country]),
                        UiColors::tint(ui.success, 0.14),
                        UiColors::tint(ui.success, 0.3),
                        ui.success,
                    )
                    .into_any_element(),
                );
            }
            Verdict::Blocked(check) => {
                info_chips.push(
                    chip(
                        trf("Region {0} — blocked", &[&check.location.country]),
                        UiColors::tint(ui.error, 0.16),
                        UiColors::tint(ui.error, 0.34),
                        ui.error,
                    )
                    .into_any_element(),
                );
            }
            Verdict::Unknown(_) => {
                info_chips.push(
                    chip(
                        tr("Region unknown").to_string(),
                        UiColors::tint(ui.error, 0.16),
                        UiColors::tint(ui.error, 0.34),
                        ui.error,
                    )
                    .into_any_element(),
                );
            }
            Verdict::Checking | Verdict::Off => {}
        }

        draft_screen(
            div()
                .child(
                    div()
                        .text_size(px(theme::TEXT_XS))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(ui.dim)
                        .child(tr("NEW SESSION · DRAFT")),
                )
                .child(
                    div()
                        .text_size(px(theme::TEXT_XL))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(ui.foreground)
                        .text_center()
                        .child(if alone {
                        trf("Write to {0} to start", &[&session.descriptor().name])
                    } else {
                        tr("Choose an agent before starting").to_string()
                    }),
            )
            .child(
                div()
                    .max_w(px(460.))
                    .text_size(px(theme::TEXT_SM))
                    .text_color(ui.text_muted)
                    .text_center()
                    .line_height(px(20.))
                    .child(if alone {
                        tr("The process and history entry appear only on your first message.")
                    } else {
                        tr(
                            "The process and history entry appear only on your first message — you can switch agents freely here.",
                        )
                    }),
            )
            .child(div().mt_2().child(switcher))
            .child(
                div()
                    .mt_1()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .justify_center()
                    .gap_1p5()
                    .children(info_chips),
            ),
        )
    }

    pub fn contains_focus(&self, window: &Window, cx: &App) -> bool {
        self.focus_handle.contains_focused(window, cx)
    }

    /// Starts the clock while Claude works, stops it when it doesn't.
    fn update_ticker(&mut self, cx: &mut Context<Self>) {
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

/// A draft with no agent connected (none turned on, installed and signed in): what to do about it
/// instead of a choice between agents that can't start.
fn render_no_agents(ui: UiColors) -> gpui::AnyElement {
    let button = |button: gpui::Stateful<gpui::Div>, action: Box<dyn gpui::Action>| {
        button.on_click(move |_, window, cx| window.dispatch_action(action.boxed_clone(), cx))
    };
    draft_screen(
        div()
        .child(
            div()
                .text_size(px(theme::TEXT_XS))
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_color(ui.dim)
                .child(tr("NEW SESSION · DRAFT")),
        )
        .child(
            div()
                .text_size(px(theme::TEXT_XL))
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_color(ui.foreground)
                .text_center()
                .child(tr("No agents connected")),
        )
        .child(
            div()
                .max_w(px(460.))
                .text_size(px(theme::TEXT_SM))
                .text_color(ui.text_muted)
                .text_center()
                .line_height(px(20.))
                .child(tr(
                    "Connect Claude Code, Google Gemini or ChatGPT in Agents Settings, or install an agent and check again.",
                )),
        )
        .child(
            div()
                .mt_2()
                .flex()
                .gap_2()
                .child(button(
                    ui::primary_button("draft-agents-settings", tr("Agents Settings…"), true, ui),
                    Box::new(crate::claude::OpenSettings),
                ))
                .child(button(
                    ui::text_button("draft-check-again", tr("Check Again"), false, ui),
                    Box::new(crate::claude::CheckAgain),
                )),
        ),
    )
}

/// The draft screen's column: centered while it fits; in a short window it scrolls from its top
/// instead of spilling over the tabs and the message field (auto margins — `justify_center` would
/// push its top out of reach).
pub(crate) fn draft_screen(column: gpui::Div) -> gpui::AnyElement {
    div()
        .id("claude-draft")
        .flex_1()
        .min_h_0()
        .w_full()
        .overflow_y_scroll()
        .flex()
        .flex_col()
        .child(
            column
                .my_auto()
                .w_full()
                .px_6()
                .py_4()
                .flex()
                .flex_col()
                .items_center()
                .gap_3(),
        )
        .into_any_element()
}

/// Until the clock under the conversation turns to its next second (it counts from the moment
/// Claude started working, not from the chat's last redraw).
fn next_tick(status: &Status) -> Duration {
    match status {
        Status::Working { since, .. } => {
            let into_second = Duration::from_nanos(since.elapsed().subsec_nanos().into());
            TICK - into_second + TICK_SLACK
        }
        _ => TICK,
    }
}

/// What the cards need of the session: everything but the conversation. Copying a long
/// conversation (tool results hold whole files) on every frame would be too slow.
fn without_entries(model: &Session) -> Session {
    let mut light = Session::new(model.info.agent_id.clone(), model.info.cwd.clone());
    light.info = model.info.clone();
    light.status = model.status.clone();
    light.pending = model.pending.clone();
    light.tasks = model.tasks.clone();
    light.background = model.background.clone();
    light.limits = model.limits.clone();
    light.context = model.context;
    light.cost_usd = model.cost_usd;
    light
}

impl Focusable for ClaudeChat {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.composer.focus_handle(cx)
    }
}

impl Render for ClaudeChat {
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
        self.refresh_search(cx);
        let session = self.session.clone();
        claude_transcript::sync(self.shown_transcript_mut(), &session, cx);
        let is_draft = session.read(cx).is_draft();
        let transcript = if loading {
            div()
                .flex_1()
                .min_h_0()
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(theme::TEXT_SM))
                .text_color(ui.dim)
                .child(tr("Loading…"))
                .into_any_element()
        } else if is_draft && self.agents.is_empty() {
            self.render_draft(cx)
        } else {
            claude_transcript::render(self, window, cx)
        };
        let search_bar = claude_search::render_bar(self, window, cx);
        // A subagent in sight: its bar on top, its line at the bottom, no cards, its own field.
        let agent_header = claude_agent_view::render_header(self, cx);
        let agent_footer = claude_agent_view::render_footer(self, cx);
        let in_agent = !self.agents.is_empty();
        let field = if self.view_only {
            None
        } else if in_agent {
            self.sync_agent_composer(window, cx)
        } else {
            Some(self.composer.clone())
        };
        let light = without_entries(session.read(cx).model());
        let cards = if in_agent {
            None
        } else {
            claude_cards::render(&mut self.cards, &session, &light, window, cx)
        };
        // Files dragged from the tree or a tab, or from the Finder onto the conversation: mentions
        // in the message (the field takes the Finder's itself, pictures as pictures).
        let drop_style = move |style: gpui::StyleRefinement| style.bg(ui.drop_target);
        let root = crate::claude_turns::scenario_actions(div(), cx)
            .key_context(if in_agent {
                "ClaudeChat ClaudeAgentView"
            } else {
                "ClaudeChat"
            })
            .track_focus(&self.focus_handle)
            .size_full()
            .flex()
            .flex_col()
            .text_color(ui.foreground)
            .drag_over::<file_tree::DraggedEntry>(move |style, _, _, _| drop_style(style))
            .drag_over::<crate::workspace::DraggedEditorTab>(move |style, _, _, _| {
                drop_style(style)
            })
            .drag_over::<gpui::ExternalPaths>(move |style, _, _, _| drop_style(style))
            .on_drop(
                cx.listener(|this, dragged: &file_tree::DraggedEntry, window, cx| {
                    let path = dragged.path.clone();
                    this.drop_mentions(vec![path], window, cx)
                }),
            )
            .on_drop(cx.listener(
                |this, dragged: &crate::workspace::DraggedEditorTab, window, cx| {
                    let path = dragged
                        .editor
                        .read(cx)
                        .document
                        .path()
                        .map(|path| path.to_path_buf());
                    this.drop_mentions(path.into_iter().collect(), window, cx)
                },
            ))
            .on_drop(
                cx.listener(|this, paths: &gpui::ExternalPaths, window, cx| {
                    this.composer
                        .update(cx, |composer, cx| composer.drop_paths(paths, window, cx))
                }),
            )
            .on_action(
                cx.listener(|this, _: &claude_agent_view::Back, window, cx| {
                    this.agent_back(window, cx)
                }),
            )
            .on_action(
                cx.listener(|this, _: &claude_agent_view::OpenLatest, window, cx| {
                    this.open_latest_agent(window, cx)
                }),
            )
            .on_action(cx.listener(|_, action: &ChooseAgent, _, cx| {
                cx.emit(ClaudeChatEvent::SwitchAgent(action.agent_id.to_string()));
            }));
        let root = crate::claude_select::actions(root, cx);
        claude_search::actions(root, cx)
            .children(agent_header)
            .children(search_bar)
            .child(transcript)
            // The cards and the field keep to the conversation's column (centered, at most
            // `COLUMN_MAX_WIDTH` wide in an editor tab); the field's own inset is 10 px.
            .children(cards.map(|cards| claude_transcript::column(cards).flex_none()))
            .children(agent_footer)
            .children(field.map(|field| {
                div().flex_none().w_full().flex().justify_center().child(
                    div()
                        .w_full()
                        .max_w(px(claude_transcript::COLUMN_MAX_WIDTH))
                        .px(px(claude_transcript::COLUMN_INSET - 10.))
                        .child(field),
                )
            }))
    }
}
