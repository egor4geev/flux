use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

use flux_agent::{ImageAttachment, Priority, UserInput};
use gpui::prelude::*;
use gpui::{
    App, Bounds, ClickEvent, Context, Entity, ExternalPaths, FocusHandle, Focusable, Image, Pixels,
    Render, Window, canvas, div, px,
};

use crate::api::ComposerEvent;
use crate::model::composer::{
    AgentTarget, Editing, EditorContext, Returned, Sent, char_byte, follow_block, is_sendable,
    shell_words,
};
use crate::services::composer::read_path;
use crate::session::{AgentSession, Attachment, EditPoint, SessionEvent, with_attachments};
use crate::ui::composer::{CONTEXT, Chips, Composer, DraftKeeper, Send, SendNow, Stop, card_ring};
use flux_base::i18n::{tr, trf};
use flux_base::motion;
use flux_base::prompt_input::{self, PromptInput, PromptInputEvent};
use flux_base::region_guard::{self, Verdict};
use flux_base::settings;
use flux_base::theme::{self, Theme};

/// The field grows up to this many rows, then scrolls.
const MESSAGE_ROWS: usize = 10;

/// A picture larger than this isn't attached (the API's limit is lower; the CLI scales).
const MAX_IMAGE_BYTES: usize = 10 * 1024 * 1024;

/// The gap between the rows of the card (banners, chips, the field, the bottom row).
const CARD_GAP: f32 = 4.;
const CARD_PADDING: f32 = 10.;
const CARD_RADIUS: f32 = 16.;
/// Two lines: the card doesn't jump as the second one is typed.
const FIELD_HEIGHT: f32 = 46.;

/// A card narrower than this keeps only the words that are needed.
const NARROW_CARD: f32 = 380.;

/// How many sent messages the field remembers as they were written: one the country check sends
/// back goes into the field as the user wrote it.
const SENT_KEPT: usize = 16;

impl Composer {
    /// The field of a chat: with what was typed there before the chat was closed.
    pub fn new(session: Entity<AgentSession>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        // A plugin's session starts with a text of its own.
        let kept = (!session.read(cx).has_draft())
            .then(|| DraftKeeper::of(&session, cx))
            .flatten();
        let mut composer = Self::without_draft(session, window, cx);
        cx.on_release(|composer, cx| composer.leave_draft(cx))
            .detach();
        if let Some((keeper, text)) = kept {
            composer.draft = Some(keeper);
            if let Some(text) = text {
                composer
                    .input
                    .update(cx, |input, cx| input.set_text(&text, cx));
            }
        }
        composer
    }

    /// A field whose text goes with it: a subagent's view.
    pub fn without_draft(
        session: Entity<AgentSession>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let agent_name = session.read(cx).descriptor().name.clone();
        let placeholder = trf("Ask {0}… @ for files, / for commands", &[&agent_name]);
        let input = cx.new(|cx| {
            PromptInput::new(placeholder, cx)
                .max_rows(MESSAGE_ROWS)
                .takes_files()
        });
        let mut subscriptions = vec![
            cx.subscribe_in(&input, window, Self::on_input),
            // The session refreshes the context meter after each turn itself; also re-sync the
            // per-agent country block when switching agents in a draft.
            cx.subscribe(
                &session,
                |this: &mut Self, session, _: &SessionEvent, cx| {
                    this.settle_taken(cx);
                    let agent_id = session.read(cx).agent_id().clone();
                    follow_block(
                        &mut this.region_refusal,
                        &region_guard::verdict_for(agent_id.as_str(), cx),
                    );
                    cx.notify();
                },
            ),
            // A draft's agent picker offers the connected agents.
            cx.observe_global::<crate::ReadyAgents>(|_, cx| cx.notify()),
        ];
        // The banner and Send follow this session's agent country check: the chat's tab is a
        // cached view, it isn't drawn again with the window.
        let mut region_refusal = None;
        let initial_agent_id = session.read(cx).agent_id().clone();
        follow_block(
            &mut region_refusal,
            &region_guard::verdict_for(initial_agent_id.as_str(), cx),
        );
        if let Some(guard) = region_guard::global(cx) {
            subscriptions.push(cx.observe(&guard, |this: &mut Self, _, cx| {
                let agent_id = this.session.read(cx).agent_id().clone();
                follow_block(
                    &mut this.region_refusal,
                    &region_guard::verdict_for(agent_id.as_str(), cx),
                );
                cx.notify();
            }));
        }
        // The meter shows what the conversation starts with (the system prompt, the tools).
        session.update(cx, |session, cx| session.refresh_context(cx));
        let attachments = Self::take_start(&session, &input, window, cx);
        #[allow(unused_mut)]
        let mut composer = Self {
            session,
            input,
            editor_context: None,
            context_hidden: false,
            attachments,
            images: Vec::new(),
            notice: None,
            prompt_analysis_task: None,
            prompt_analysis: None,
            suggestions: None,
            dismissed: None,
            model_choice: None,
            effort_choice: None,
            mode_choice: None,
            menu: None,
            menu_leaving: None,
            chips_leaving: None,
            chips_height: Rc::default(),
            recall_bounds: Rc::default(),
            card_bounds: None,
            picker_bounds: HashMap::new(),
            shell_mode: false,
            buttons: None,
            swapped: None,
            was_empty: true,
            editing: None,
            agent: None,
            taken: Vec::new(),
            menu_pressed: None,
            shell_answer: None,
            reply: None,
            region_refusal,
            sent: Vec::new(),
            docked_above: false,
            board_recall: None,
            on_show_board: None,
            board_annotations: Vec::new(),
            on_remove_annotation: None,
            on_annotations_sent: None,
            draft: None,
            _subscriptions: subscriptions,
        };
        #[cfg(feature = "scenario")]
        composer.scenario_chips();
        composer
    }

    /// A plugin's session starts with its context and text, the field taking the keyboard
    /// (part 10.3).
    fn take_start(
        session: &Entity<AgentSession>,
        input: &Entity<PromptInput>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<Attachment> {
        let Some(draft) = session.update(cx, |session, _| session.take_draft()) else {
            return Vec::new();
        };
        if let Some(prompt) = draft.prompt {
            input.update(cx, |input, cx| input.set_text(&prompt, cx));
        }
        window.focus(&input.focus_handle(cx));
        draft.attachments
    }

    /// UI scenarios: chips without the workspace and the clipboard —
    /// `FLUX_SCENARIO_CLAUDE_CONTEXT=src/main.rs:12:20`, `FLUX_SCENARIO_CLAUDE_IMAGES=a.png:b.jpg`.
    #[cfg(feature = "scenario")]
    fn scenario_chips(&mut self) {
        crate::services::composer::scenario_chips(&mut self.editor_context, &mut self.images);
    }

    fn on_input(
        &mut self,
        _: &Entity<PromptInput>,
        event: &PromptInputEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            PromptInputEvent::Changed => {
                self.notice = None;
                self.enter_shell_mode(cx);
                self.update_suggestions(cx);
                self.keep_draft_soon(cx);
                self.analyze_draft(cx);
                cx.notify();
            }
            PromptInputEvent::SelectionChanged => self.update_suggestions(cx),
            PromptInputEvent::ImagePasted(image) if !self.shell_mode => {
                self.attach(image.clone(), cx)
            }
            PromptInputEvent::ImagePasted(_) => {}
            // A `!` command takes the files' paths.
            PromptInputEvent::FilesPasted(paths) if self.shell_mode => {
                let text = shell_words(paths);
                self.input.update(cx, |input, cx| input.insert(&text, cx));
            }
            PromptInputEvent::FilesPasted(paths) => self.add_paths(paths.clone(), window, cx),
            PromptInputEvent::BackspaceAtStart if self.shell_mode => self.leave_shell_mode(cx),
            PromptInputEvent::BackspaceAtStart | PromptInputEvent::UpWhenEmpty => {}
        }
    }

    pub fn focus(&self, window: &mut Window, cx: &App) {
        window.focus(&self.input.focus_handle(cx));
    }

    /// Makes this the field of a subagent's view (the chat sets it as the agent in sight changes).
    pub fn set_agent(&mut self, agent: Option<AgentTarget>, cx: &mut Context<Self>) {
        if self.agent != agent {
            self.agent = agent;
            cx.notify();
        }
    }

    /// A `!` typed (or pasted) first into the empty field: shell mode, the `!` becomes its badge.
    fn enter_shell_mode(&mut self, cx: &mut Context<Self>) {
        let text = self.input.read(cx).text();
        let was_empty = std::mem::replace(&mut self.was_empty, text.is_empty());
        if self.shell_mode
            || !settings::agents(cx).shell_commands
            || self.editing.is_some()
            || self.agent.is_some()
            || !was_empty
            || !text.starts_with('!')
        {
            return;
        }
        self.shell_mode = true;
        let rest = text[1..].to_string();
        self.was_empty = rest.is_empty();
        self.input.update(cx, |input, cx| input.set_text(&rest, cx));
        self.close_suggestions(cx);
        cx.notify();
    }

    /// Back to a message for Claude (⌫ in the empty field, Esc); the text stays.
    fn leave_shell_mode(&mut self, cx: &mut Context<Self>) {
        self.shell_mode = false;
        cx.notify();
    }

    /// A sent message back in the field, to change and send again (part 10.2): its text and
    /// pictures under a banner; sending continues the conversation from just before it, Esc puts
    /// the field's draft back.
    pub fn start_edit(
        &mut self,
        point: EditPoint,
        text: &str,
        images: Vec<Arc<Image>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let draft = self.input.read(cx).text();
        let draft_images = std::mem::replace(&mut self.images, images);
        // Editing another message keeps the draft from before the first one.
        let (draft, draft_images) = match self.editing.take() {
            Some(previous) => (previous.draft, previous.draft_images),
            None => (draft, draft_images),
        };
        self.editing = Some(Editing {
            point,
            draft,
            draft_images,
        });
        self.shell_mode = false;
        // The message's mentions are in its text already.
        self.context_hidden = true;
        self.was_empty = text.is_empty();
        self.input.update(cx, |input, cx| input.set_text(text, cx));
        self.close_suggestions(cx);
        self.focus(window, cx);
        cx.notify();
    }

    /// Esc on an edit: the field gets back what it held before.
    pub(in crate::ui::composer) fn cancel_edit(&mut self, cx: &mut Context<Self>) {
        let Some(editing) = self.editing.take() else {
            return;
        };
        self.images = editing.draft_images;
        self.was_empty = editing.draft.is_empty();
        self.input
            .update(cx, |input, cx| input.set_text(&editing.draft, cx));
        cx.notify();
    }

    /// Nothing is typed: a new question card may take the keyboard from the field.
    pub fn is_empty(&self, cx: &App) -> bool {
        self.input.read(cx).is_empty()
    }

    /// Puts text at the caret (a mention from ⌥⌘K, "Fix with Claude") and focuses the field.
    pub fn insert(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.input.update(cx, |input, cx| {
            let before = input.text();
            let caret = input.cursor();
            let needs_space = before[..char_byte(&before, caret)]
                .chars()
                .last()
                .is_some_and(|c| !c.is_whitespace());
            let mut text = if needs_space {
                format!(" {text}")
            } else {
                text.to_string()
            };
            // A mention ends with a space: typing goes on after it, and no list opens for it.
            if !text.ends_with(char::is_whitespace) {
                text.push(' ');
            }
            input.insert(&text, cx);
        });
        self.focus(window, cx);
    }

    /// Types `text` at the caret, as typed in the field: a key pressed while the conversation had
    /// the keyboard (a selection in it).
    pub fn type_text(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.input.update(cx, |input, cx| input.insert(text, cx));
        self.focus(window, cx);
    }

    /// A plugin's text (API 0.12) after what is typed, a blank line apart, the caret at its end.
    /// While a sent message is edited it goes into the draft that comes back after it; a shell
    /// command being typed becomes a text with its `!` — the plugin's text must not run with it.
    pub fn add_to_draft(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        let joined = |typed: String| match typed.trim_end() {
            "" => text.to_string(),
            typed => format!("{typed}\n\n{text}"),
        };
        if let Some(editing) = &mut self.editing {
            editing.draft = joined(std::mem::take(&mut editing.draft));
        } else {
            let mut typed = self.input.read(cx).text();
            if std::mem::take(&mut self.shell_mode) && !typed.is_empty() {
                typed.insert(0, '!');
            }
            // Not empty before the change: a text starting with `!` doesn't start shell mode.
            self.was_empty = false;
            let text = joined(typed);
            self.input.update(cx, |input, cx| input.set_text(&text, cx));
            self.close_suggestions(cx);
        }
        self.focus(window, cx);
        cx.notify();
    }

    /// The workspace tells the field which file and lines the user works in (when sharing the
    /// selection is on in the settings).
    pub fn set_editor_context(&mut self, context: Option<EditorContext>, cx: &mut Context<Self>) {
        // UI scenarios: the chip of `FLUX_SCENARIO_CLAUDE_CONTEXT` stays — no editor is open
        // there to give it, and the window's update would take it away.
        #[cfg(feature = "scenario")]
        if crate::services::composer::scenario_context_set() {
            return;
        }
        if self.editor_context != context {
            self.editor_context = context;
            self.context_hidden = false;
            cx.notify();
        }
    }

    /// The chip that goes with the message, if any.
    pub(in crate::ui::composer) fn shown_context(&self) -> Option<&EditorContext> {
        self.editor_context
            .as_ref()
            .filter(|_| !self.context_hidden)
    }

    fn attach(&mut self, image: Image, cx: &mut Context<Self>) {
        if !is_sendable(image.format) {
            self.notice = Some(tr("Only PNG, JPEG, GIF and WebP pictures can be attached").into());
        } else if image.bytes.len() > MAX_IMAGE_BYTES {
            self.notice = Some(tr("The picture is larger than 10 MB").into());
        } else if !self.images.iter().any(|known| known.id() == image.id()) {
            self.images.push(Arc::new(image));
            self.notice = None;
        }
        cx.notify();
    }

    /// Files dropped on the field (or elsewhere on the chat): pictures are attached, other files and
    /// folders mentioned.
    pub(crate) fn drop_paths(
        &mut self,
        paths: &ExternalPaths,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.add_paths(paths.paths().to_vec(), window, cx)
    }

    /// Pictures attached, other files and folders mentioned.
    pub(in crate::ui::composer) fn add_paths(
        &mut self,
        paths: Vec<std::path::PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.shell_mode {
            return;
        }
        let root = self.session.read(cx).model().info.cwd.clone();
        let mut mentions = Vec::new();
        for path in &paths {
            if let Some(result) = read_path(path, &root, &mut mentions) {
                match result {
                    Ok(image) => self.attach(image, cx),
                    Err(err) => self.notice = Some(err.to_string().into()),
                }
            }
        }
        if !mentions.is_empty() {
            self.insert(&(mentions.join(" ") + " "), window, cx);
        }
        self.focus(window, cx);
        cx.notify();
    }

    // --- Sending ---

    pub(in crate::ui::composer) fn send(
        &mut self,
        priority: Option<Priority>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let text = self.input.read(cx).text();
        let body = text.trim();
        if self.shell_mode {
            return self.run_command(body, priority.is_some(), window, cx);
        }
        if self.send_reply(body, priority.is_some(), cx)
            || self.send_board_annotations(body, priority, window, cx)
        {
            return;
        }
        if body.is_empty() && self.images.is_empty() && self.attachments.is_empty() {
            if priority.is_some() {
                self.send_first_waiting(cx);
            }
            return;
        }
        if self.run_own_command(body, window, cx) {
            return;
        }
        // The country check blocks this session's agent: the message stays in the field, the banner
        // says why.
        let agent_id = self.session.read(cx).agent_id().clone();
        if region_guard::verdict_for(agent_id.as_str(), cx).blocks() {
            return;
        }
        // A slash command must stay first: no mention in front of it.
        let mut message = String::new();
        if let Some(context) = self.shown_context()
            && !body.starts_with('/')
        {
            message.push_str(&context.mention());
            message.push(' ');
        }
        message.push_str(body);
        let written = self.enhance_message(&mut message, body);
        // A subagent's view: Claude passes the message on (the CLI has no way to the agent).
        if let Some(agent) = &self.agent {
            message = agent.message(&message);
        }
        // A plugin's attachments go first (part 10.3); a slash command keeps them for later.
        let attach = !self.attachments.is_empty() && !body.starts_with('/');
        if attach {
            message = with_attachments(&self.attachments, &message);
        }
        let images = self
            .images
            .iter()
            .map(|image| ImageAttachment {
                media_type: image.format.mime_type().to_string(),
                data: image.bytes.clone().into(),
            })
            .collect();
        let working = self.session.read(cx).model().is_working();
        // ⌘↵ in a subagent's view would stop Claude's turn, and a foreground agent with it.
        let priority = priority.filter(|_| working && self.agent.is_none());
        let input = UserInput {
            text: message,
            images,
            priority,
        };
        // An edited message: the conversation goes on from just before the old one.
        if let Some(editing) = self.editing.take() {
            let input = UserInput {
                priority: None,
                ..input
            };
            self.session.update(cx, |session, cx| {
                session.send_edited(editing.point, input, cx)
            });
            self.images = editing.draft_images;
            self.was_empty = editing.draft.is_empty();
            self.input
                .update(cx, |input, cx| input.set_text(&editing.draft, cx));
            self.notice = None;
            self.close_suggestions(cx);
            self.focus(window, cx);
            cx.notify();
            return;
        }
        let sent = input.text.clone();
        let before = self.session.read(cx).model().entries.len();
        self.session
            .update(cx, |session, cx| session.send(input, cx));
        // The process couldn't start: the text stays for another try. A message that waits for
        // the country check leaves the field like a sent one (it comes back if Claude is blocked).
        let session = self.session.read(cx);
        if session.model().entries.len() == before && !session.waits_for_region() {
            return;
        }
        self.remember(
            sent,
            Returned {
                text: written,
                images: self.images.clone(),
                attachments: if attach {
                    self.attachments.clone()
                } else {
                    Vec::new()
                },
            },
        );
        // The chips go with the message: they fade out as their row folds away (when none
        // stays).
        // Staged board notes are sent via `send_board_annotations` above.
        let leaving = Chips {
            context: self.shown_context().cloned(),
            attachments: self.sent_attachments(attach),
            images: self.images.clone(),
            board_annotations: Vec::new(),
            notice: self.notice.clone(),
        };
        self.input.update(cx, |input, cx| input.set_text("", cx));
        self.images.clear();
        if attach {
            self.attachments.clear();
        }
        self.context_hidden = true;
        self.notice = None;
        self.chips_leaving = (motion::enabled()
            && !self.shell_mode
            && !leaving.is_empty()
            && self.attachments.is_empty())
        .then(|| motion::Leaving::new(leaving));
        self.close_suggestions(cx);
        self.focus(window, cx);
        cx.notify();
    }

    /// Esc: the innermost thing first — a list without rows, an edit, an answer being written, a
    /// permission (declined from the empty field) — then the agent's work ([`Self::stop_work`]).
    fn stop(&mut self, _: &Stop, _window: &mut Window, cx: &mut Context<Self>) {
        if self.suggestions.is_some() {
            self.dismiss_suggestions(cx);
        } else if self.editing.is_some() {
            self.cancel_edit(cx);
        } else if self.agent.is_some() {
            // A subagent's view: Esc goes back to the session; the bar above stops the agent.
            cx.propagate();
        } else if self.shell_mode && !self.session.read(cx).model().is_working() {
            self.leave_shell_mode(cx);
        } else if self.reply.as_ref().is_some_and(|reply| {
            reply.asked && reply.kind != crate::model::cards::ReplyKind::Permission
        }) {
            cx.emit(ComposerEvent::DropReply);
        } else if self.escape_declines(cx) {
            cx.emit(ComposerEvent::Decline);
        } else if !self.stop_work(cx) {
            cx.propagate();
        }
    }

    /// Stops the agent's turn, otherwise the running `!` command; whether there was something to
    /// stop.
    pub(in crate::ui::composer) fn stop_work(&mut self, cx: &mut Context<Self>) -> bool {
        let session = self.session.read(cx);
        let (working, shell) = (session.model().is_working(), session.running_shell());
        self.session.update(cx, |session, cx| match shell {
            _ if working => session.interrupt(cx),
            Some(id) => session.stop_shell(id, cx),
            None => {}
        });
        working || shell.is_some()
    }

    /// The card's width: the row under the field and the lists above it follow it, at once.
    fn measure_card(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let this = cx.entity().downgrade();
        let measure = canvas(
            move |bounds, _, cx| {
                this.update(cx, |this, cx| {
                    let width = |bounds: Bounds<Pixels>| bounds.size.width;
                    if this.card_bounds.map(width) != Some(width(bounds)) {
                        cx.notify();
                    }
                    this.card_bounds = Some(bounds);
                })
                .ok();
            },
            |_, _, _, _| {},
        );
        measure.absolute().top_0().left_0().size_full()
    }

    /// The card is narrow (as last drawn): only what is needed keeps its words.
    pub(in crate::ui::composer) fn narrow(&self) -> bool {
        self.card_bounds
            .is_some_and(|bounds| bounds.size.width < px(NARROW_CARD))
    }

    fn on_keys(&self, root: gpui::Div, cx: &mut Context<Self>) -> gpui::Div {
        root.key_context(CONTEXT)
            .on_action(cx.listener(|this, _: &Send, window, cx| this.send(None, window, cx)))
            .on_action(cx.listener(|this, _: &SendNow, window, cx| {
                this.send(Some(Priority::Now), window, cx)
            }))
            .on_action(cx.listener(Self::stop))
            .on_action(cx.listener(Self::cycle_mode))
            .on_action(
                cx.listener(|this, _: &prompt_input::MenuNext, _, cx| this.move_selection(1, cx)),
            )
            .on_action(cx.listener(|this, _: &prompt_input::MenuPrevious, _, cx| {
                this.move_selection(-1, cx)
            }))
            .on_action(
                cx.listener(|this, _: &prompt_input::MenuAccept, window, cx| {
                    let selected = this.suggestions.as_ref().map_or(0, |open| open.selected);
                    this.accept(selected, window, cx)
                }),
            )
            .on_action(cx.listener(|this, _: &prompt_input::MenuDismiss, _, cx| {
                this.dismiss_suggestions(cx)
            }))
    }

    // --- The country check (part «Флаг страны») ---

    pub(in crate::ui::composer) fn sent_attachments(&self, attach: bool) -> Vec<Attachment> {
        if attach {
            self.attachments.clone()
        } else {
            Vec::new()
        }
    }

    pub(in crate::ui::composer) fn remember_sent(&mut self, message: String, returned: Returned) {
        self.remember(message, returned);
    }

    fn remember(&mut self, message: String, returned: Returned) {
        if self.sent.len() == SENT_KEPT {
            self.sent.remove(0);
        }
        self.sent.push(Sent { message, returned });
    }

    /// What this field sent as `input`, as it was written; `None` — it didn't send it.
    pub fn recall(&mut self, input: &UserInput) -> Option<Returned> {
        let index = self
            .sent
            .iter()
            .rposition(|sent| sent.message == input.text)?;
        Some(self.sent.remove(index).returned)
    }

    /// Messages the country check sent back: their text goes before what is typed, a blank line
    /// apart, their pictures and attachments back to the chips. While a sent message is edited
    /// they go into the draft that comes back after it.
    pub fn put_back(&mut self, returned: Vec<Returned>, cx: &mut Context<Self>) {
        if returned.is_empty() {
            return;
        }
        let mut texts = Vec::new();
        let mut images = Vec::new();
        for message in returned {
            if !message.text.trim().is_empty() {
                texts.push(message.text);
            }
            images.extend(message.images);
            for attachment in message.attachments {
                if !self.attachments.contains(&attachment) {
                    self.attachments.push(attachment);
                }
            }
        }
        let joined = |typed: String| {
            let mut parts = texts.clone();
            if !typed.trim().is_empty() {
                parts.push(typed);
            }
            parts.join("\n\n")
        };
        let mut seen = std::collections::HashSet::new();
        if let Some(editing) = &mut self.editing {
            editing.draft = joined(std::mem::take(&mut editing.draft));
            images.append(&mut editing.draft_images);
            images.retain(|image| seen.insert(image.id()));
            editing.draft_images = images;
        } else {
            // A message isn't a shell command: a command being typed stays, with its `!`.
            let mut typed = self.input.read(cx).text();
            if std::mem::take(&mut self.shell_mode) && !typed.is_empty() {
                typed.insert(0, '!');
            }
            let text = joined(typed);
            // Not empty before the change: a message starting with `!` doesn't start shell mode.
            self.was_empty = false;
            self.input.update(cx, |input, cx| input.set_text(&text, cx));
            images.append(&mut self.images);
            images.retain(|image| seen.insert(image.id()));
            self.images = images;
            self.close_suggestions(cx);
        }
        self.notice = None;
        cx.notify();
    }

    /// Tells the composer whether the progress strip sits docked on its top edge (zero top gap).
    pub(crate) fn set_docked_above(&mut self, docked: bool) {
        self.docked_above = docked;
    }

    /// Shows or hides the "Board" recall button in the composer footer when the board is dismissed
    /// (`Some(has_news)` shows the button, with a blue news dot when `has_news` is true; part 1.6).
    pub(crate) fn set_board_recall(
        &mut self,
        recall: Option<bool>,
        on_show: Option<crate::ui::composer::ShowBoardCallback>,
    ) {
        self.board_recall = recall;
        self.on_show_board = on_show;
    }

    /// Whether any floating popup of the composer (picker menu or `@`/`/` suggestions list) is on
    /// screen and may overlap a live board stage.
    pub fn has_open_overlay(&self) -> bool {
        self.menu.is_some()
            || self.menu_leaving.as_ref().is_some_and(|l| !l.done())
            || self.suggestions.is_some()
    }
}

impl Focusable for Composer {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.input.focus_handle(cx)
    }
}

impl Render for Composer {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ui = Theme::ui(cx);
        // The country check: per-agent verdict, keeping its refusal while checking again.
        let (agent_id, agent_name) = {
            let session = self.session.read(cx);
            (
                session.agent_id().as_str().to_string(),
                session.descriptor().name.clone(),
            )
        };
        let verdict = region_guard::verdict_for(&agent_id, cx);
        follow_block(&mut self.region_refusal, &verdict);
        let blocked = verdict.blocks();
        let rechecking = self.region_refusal.is_some() && verdict == Verdict::Checking;
        let placeholder = self.placeholder(&agent_name, blocked || rechecking, cx);
        self.input
            .update(cx, |input, _| input.set_placeholder(placeholder));
        let has_message = !self.input.read(cx).is_empty()
            || !self.shell_mode && (!self.images.is_empty() || !self.board_annotations.is_empty());
        self.note_buttons(has_message, window, cx);
        let focused = self.input.focus_handle(cx).is_focused(window);
        let queue = self.render_queue(self.narrow(), ui, cx);
        let banners = self.render_banners(&agent_name, rechecking, ui, cx);
        let chips = self.render_chips(CARD_GAP, ui, window, cx);
        let footer = self.render_footer(has_message, blocked, cx);
        let list = self.render_list(ui, cx);
        let menus = self.render_menus(window, cx);
        let card = div()
            .id("claude-composer-card")
            .relative()
            .flex()
            .flex_col()
            .gap(px(CARD_GAP))
            .p(px(CARD_PADDING))
            .rounded(px(CARD_RADIUS))
            .bg(ui.editor)
            .border_1()
            .drag_over::<ExternalPaths>(move |style, _, _, _| {
                style.border_color(ui.focus_border).bg(ui.drop_target)
            })
            .on_drop(cx.listener(|this, paths: &ExternalPaths, window, cx| {
                this.drop_paths(paths, window, cx)
            }))
            // A click on the card's padding goes to the field.
            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.focus(window, cx)))
            .children(banners)
            .children(chips)
            .child(
                div()
                    .min_h(px(FIELD_HEIGHT))
                    .px(px(6.))
                    .pt(px(4.))
                    .flex()
                    .items_start()
                    .gap(px(6.))
                    .children(self.render_shell_badge(ui))
                    .child(div().flex_1().min_w_0().child(self.input.clone())),
            )
            .child(footer)
            .child(self.measure_card(cx));
        let card = card_ring(card, focused, self.shell_mode, ui);
        let top_pad = if self.docked_above && queue.is_none() {
            0.
        } else {
            8.
        };
        self.on_keys(div(), cx)
            .flex()
            .flex_col()
            .px(px(10.))
            .pt(px(top_pad))
            .pb(px(12.))
            .font_family(theme::ui_font())
            .text_size(px(theme::TEXT_MD))
            .children(queue)
            .child(card)
            .children(list)
            .children(menus)
    }
}
