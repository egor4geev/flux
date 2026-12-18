use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, Instant};

use flux_plugin::api::events::UiEvent;
use flux_plugin::api::ui::{
    Composed, ConversationChange, ConversationSpec, FileSpec, History, ImageShape, ImageSpec,
    LinkPreview, Message, MessagePart, MessageQuote, MessageTranscript, RichSpan, RowAction,
    TranscriptState, VideoKind,
};
use gpui::prelude::*;
use gpui::{
    AnyElement, App, Bounds, ClickEvent, ClipboardItem, Context, DismissEvent, Entity,
    EventEmitter, ExternalPaths, FocusHandle, Focusable, FontWeight, Hsla, InteractiveText,
    KeyDownEvent, ListAlignment, ListOffset, ListState, MouseButton, MouseDownEvent, ObjectFit,
    Pixels, Point, Render, SharedString, StyledText, WeakEntity, Window, div, img, list, px,
    relative,
};

use crate::base::components as ui;
use crate::base::context_menu::ContextMenu;
use crate::base::icons::{IconName, icon, plugin_icon};
use crate::base::markdown::{self, Block, CodeBlock};
use crate::base::prompt_input::{self, PromptInput, PromptInputEvent};
use crate::base::selection::{self, Collect, Joint, Selection};
use crate::base::theme::{self, Theme, UiColors};
use crate::i18n::{tr, trf};
use crate::media::image_popup::{self, MediaItem, VideoItem};
use crate::media::image_view::ImageSource;
use crate::plugins::actions::{
    ChooseAction, CopyText, OpenPart, RevealPart, SavePartAs, SelectMessage, SendWith,
};
use crate::plugins::model::conversation::markup;
use crate::plugins::ui::conversation::view::{
    CONTEXT, CancelEdit, ClearSelection, Code, Conversation, ConversationEvent, CopySelection,
    FIELD_CONTEXT, FormatBold, FormatItalic, FormatLink, FormatMonospace, FormatSpoiler,
    FormatStrikethrough, Look, Mark, Menu, Send, ShowFieldMenu, TEXT_SIZE, TranscriptOverlay,
    Viewer, blurred_preview, code_parts_changed, day_divider, dirs_downloads, drag_listener,
    field_bar, file_size, fit, format_marks, is_picture, is_web_link, layout_same, link_marks,
    loading_pill, local_seconds, message_text, natural_width, offers, open_with_system, quote,
    quote_block, quote_lines, render_avatar, render_meta, render_notice, render_picture,
    reveal_path, rich_runs, same_run, save_pasted, select_key, selectable_texts, shown_addresses,
    stretch, styling, unix_now, unread_divider, window_active,
};
use crate::plugins::ui::conversation::{keyboard, media, panel, poll, selecting};

/// The feed's column: centered, no wider than this.
pub(in crate::plugins::ui::conversation) const COLUMN_WIDTH: f32 = 760.;

pub(in crate::plugins::ui::conversation) const COLUMN_PADDING: f32 = 12.;

/// A bubble is no wider than this, and than [`BUBBLE_SHARE`] of the column.
const BUBBLE_WIDTH: f32 = 600.;

const BUBBLE_SHARE: f32 = 0.86;

const BUBBLE_RADIUS: f32 = 12.;

/// The corner of a bubble toward its author's side, on the last of a run.
const TAIL_RADIUS: f32 = 4.;

pub(in crate::plugins::ui::conversation::view) const BUBBLE_PADDING_X: f32 = 12.;

const BUBBLE_PADDING_Y: f32 = 7.;

const AVATAR_SIZE: f32 = 34.;

const AVATAR_GAP: f32 = 10.;

/// Between messages of different authors, and within a run.
const MESSAGE_GAP: f32 = 10.;

const RUN_GAP: f32 = 3.;

pub(in crate::plugins::ui::conversation) const PHOTO_WIDTH: f32 = 360.;

pub(in crate::plugins::ui::conversation) const PHOTO_HEIGHT: f32 = 360.;

const ALBUM_GAP: f32 = 3.;

const STICKER_SIZE: f32 = 160.;

pub(in crate::plugins::ui::conversation::view) const FILE_ICON: f32 = 38.;

/// The thumbnail of a picture file's chip in the field.
const CHIP_THUMBNAIL: f32 = 18.;

/// Two tall screens are laid out above and below what is seen so fast scrolling past photos and
/// videos never hits unmeasured zero-height items.
const OVERDRAW: f32 = 2000.;

/// Ask for older / newer history this many items before the edge becomes visible.
const LOAD_AHEAD: usize = 8;

/// `visible` goes out at most this often while scrolling.
pub(in crate::plugins::ui::conversation) const VISIBLE_EVERY: Duration = Duration::from_millis(200);

/// `draft-changed` goes out this long after the typing stops.
const DRAFT_DELAY: Duration = Duration::from_millis(300);

/// A revealed message stays marked this long.
const REVEAL_MARK: Duration = Duration::from_millis(1400);

pub(in crate::plugins::ui::conversation) const LINE_HEIGHT: f32 = 19.;

impl EventEmitter<ConversationEvent> for Conversation {}

impl Focusable for Conversation {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Conversation {
    pub fn new(plugin: SharedString, spec: ConversationSpec, cx: &mut Context<Self>) -> Self {
        let placeholder = spec
            .composer
            .as_ref()
            .map(|composer| composer.placeholder.clone())
            .unwrap_or_default();
        let input = cx.new(|cx| {
            let mut input = PromptInput::new(placeholder, cx).max_rows(8).takes_files();
            input.set_styling(styling(&spec), cx);
            input
        });
        let subscriptions = vec![
            cx.subscribe(&input, Self::on_input),
            cx.on_release(|this, cx| this.media.release_all(cx)),
        ];
        let list = ListState::new(0, ListAlignment::Bottom, px(OVERDRAW));
        let media = media::Media::new(plugin.clone());
        Self {
            plugin,
            spec,
            messages: HashMap::new(),
            order: Vec::new(),
            list,
            older: History::Complete,
            newer: History::Complete,
            asked_older: false,
            asked_newer: false,
            unread_from: None,
            filled: false,
            reply_to: None,
            editing: None,
            take_keyboard: false,
            input,
            attachments: Vec::new(),
            plugin_draft: None,
            draft_timer: None,
            sight: Rc::default(),
            visible_sent: None,
            shown: true,
            visible_at: None,
            visible_timer: None,
            at_bottom: true,
            revealed: None,
            open_spoilers: HashSet::new(),
            code: HashMap::new(),
            selection: None,
            drawn: Rc::default(),
            frame: 0,
            viewer: None,
            field_bounds: Rc::default(),
            menu: None,
            media,
            panel: panel::Panel::new(),
            pinned: None,
            suggest: Default::default(),
            reply_keyboard: None,
            keyboard_open: false,
            selecting: None,
            forwarding: None,
            polls: poll::Polls::default(),
            reacting: None,
            send_bounds: Rc::default(),
            transcripts: HashMap::new(),
            last_column: COLUMN_WIDTH - 2. * COLUMN_PADDING,
            title: None,
            focus_handle: cx.focus_handle(),
            _subscriptions: subscriptions,
        }
    }

    /// Where the field was drawn last (part 5): a plugin's picker opens above it.
    pub fn field_bounds(&self) -> Rc<std::cell::Cell<Option<Bounds<Pixels>>>> {
        self.field_bounds.clone()
    }

    /// The title of the view's header, as the view is set.
    pub fn set_title(&mut self, title: Option<SharedString>) {
        self.title = title;
    }

    /// The element's spec in the window's new view: the field, the actions.
    pub fn set_spec(&mut self, spec: &ConversationSpec, cx: &mut Context<Self>) {
        if self.spec == *spec {
            return;
        }
        let placeholder = keyboard::field_placeholder(
            spec.composer
                .as_ref()
                .map(|composer| composer.placeholder.as_str()),
            self.reply_keyboard.as_ref(),
        );
        self.input.update(cx, |input, cx| {
            input.set_placeholder(placeholder);
            input.set_styling(styling(spec), cx);
        });
        self.spec = spec.clone();
        cx.notify();
    }

    /// A bot's keyboard over the field came, or went (part 5): a new one shows as the bot asks
    /// (`open`), the same one again keeps the user's ⌨; its placeholder takes the field's.
    fn set_reply_keyboard(
        &mut self,
        keyboard: Option<flux_plugin::api::ui::ReplyKeyboard>,
        cx: &mut Context<Self>,
    ) {
        if self.reply_keyboard == keyboard {
            return;
        }
        self.keyboard_open = keyboard.as_ref().is_some_and(|keyboard| keyboard.open);
        self.reply_keyboard = keyboard;
        let placeholder = keyboard::field_placeholder(
            self.spec
                .composer
                .as_ref()
                .map(|composer| composer.placeholder.as_str()),
            self.reply_keyboard.as_ref(),
        );
        self.input
            .update(cx, |input, _| input.set_placeholder(placeholder));
    }

    pub(in crate::plugins::ui::conversation) fn emit(
        &self,
        event: UiEvent,
        cx: &mut Context<Self>,
    ) {
        cx.emit(ConversationEvent::Ui(event));
    }

    /// The conversation came into sight or went out of it (its window shown or hidden, its tab
    /// the active one or not). Out of sight nothing is `visible`; back, the range goes again.
    pub fn set_shown(&mut self, shown: bool, cx: &mut Context<Self>) {
        if self.shown == shown {
            return;
        }
        self.shown = shown;
        self.visible_sent = None;
        self.visible_timer = None;
        cx.notify();
    }

    // --- Changes ---

    /// Applies transcript overlay updates for messages in this conversation (API 0.10).
    pub fn apply_transcripts(&mut self, items: Vec<MessageTranscript>, cx: &mut Context<Self>) {
        if items.is_empty() {
            return;
        }
        let mut changed = false;
        let mut remeasure = Vec::new();
        for item in items {
            let prev = self.transcripts.get(&item.message);
            let collapsed = match prev {
                Some(prev)
                    if prev.state == TranscriptState::Ready
                        && item.state == TranscriptState::Ready =>
                {
                    prev.collapsed
                }
                _ => false,
            };
            let next = TranscriptOverlay {
                state: item.state,
                text: item.text,
                action: item.action,
                collapsed,
            };
            if prev == Some(&next) {
                continue;
            }
            let layout_changed =
                prev.is_some_and(TranscriptOverlay::expands_layout) || next.expands_layout();
            if layout_changed {
                remeasure.push(item.message.clone());
            }
            self.transcripts.insert(item.message, next);
            changed = true;
        }
        for id in &remeasure {
            if let Some(ix) = self.position(id) {
                self.remeasure(ix);
            }
        }
        if changed {
            cx.notify();
        }
    }

    /// Removes transcript overlays for the given message ids (API 0.10).
    pub fn clear_transcripts(&mut self, messages: &[String], cx: &mut Context<Self>) {
        let mut any = false;
        for id in messages {
            if let Some(removed) = self.transcripts.remove(id) {
                any = true;
                if removed.expands_layout()
                    && let Some(ix) = self.position(id)
                {
                    self.remeasure(ix);
                }
            }
        }
        if any {
            cx.notify();
        }
    }

    fn toggle_transcript(&mut self, message_id: &str, cx: &mut Context<Self>) {
        if let Some(entry) = self.transcripts.get_mut(message_id)
            && entry.state == TranscriptState::Ready
        {
            entry.collapsed = !entry.collapsed;
            if let Some(ix) = self.position(message_id) {
                self.remeasure(ix);
            }
            cx.notify();
        }
    }

    /// Applies the plugin's changes in order.
    pub fn apply(&mut self, changes: Vec<ConversationChange>, cx: &mut Context<Self>) {
        for change in changes {
            match change {
                ConversationChange::Put(messages) => {
                    let ids: Vec<String> =
                        messages.iter().map(|message| message.id.clone()).collect();
                    for message in messages {
                        self.put(message);
                    }
                    // What is on screen may have changed (a new message at the bottom): the next
                    // frame's range goes without waiting for its turn.
                    self.visible_at = None;
                    self.update_viewer(cx);
                    // A voice message or a video whose ▶ was pressed before its file came plays.
                    self.media_put(&ids, cx);
                }
                ConversationChange::Remove(ids) => {
                    for id in ids {
                        self.remove(&id);
                    }
                }
                ConversationChange::Clear => {
                    self.messages.clear();
                    self.order.clear();
                    self.code.clear();
                    self.open_spoilers.clear();
                    self.transcripts.clear();
                    self.selection = None;
                    self.selecting = None;
                    self.list.reset(0);
                    self.filled = false;
                    self.visible_sent = None;
                }
                ConversationChange::Older(history) => {
                    if self.older != history {
                        self.older = history;
                        self.asked_older = false;
                    }
                }
                ConversationChange::Newer(history) => {
                    if self.newer != history {
                        self.newer = history;
                        self.asked_newer = false;
                    }
                }
                ConversationChange::UnreadFrom(id) => {
                    let before = self.unread_from.take();
                    self.unread_from = id;
                    // The line moves: the messages it leaves and comes to are measured again.
                    for id in before.iter().chain(self.unread_from.clone().iter()) {
                        if let Some(ix) = self.position(id) {
                            self.remeasure(ix);
                        }
                    }
                }
                ConversationChange::Reveal(id) => self.reveal(&id),
                ConversationChange::ReplyTo(quote) => {
                    // Replying leaves an edit, as the messengers do, and a forwarding (part 5).
                    if quote.is_some() {
                        if self.editing.is_some() {
                            self.leave_editing(cx);
                            self.emit(UiEvent::EditCancelled, cx);
                        }
                        if self.forwarding.take().is_some() {
                            self.emit(UiEvent::ForwardCancelled, cx);
                        }
                        self.take_keyboard = true;
                    }
                    self.reply_to = quote;
                }
                // Forwarding (part 5) leaves the quote being answered and an edit.
                ConversationChange::Forwarding(quote) => {
                    if quote.is_some() {
                        if self.editing.is_some() {
                            self.leave_editing(cx);
                            self.emit(UiEvent::EditCancelled, cx);
                        }
                        if self.reply_to.take().is_some() {
                            self.emit(UiEvent::ReplyCancelled, cx);
                        }
                        self.take_keyboard = true;
                    }
                    self.forwarding = quote;
                }
                ConversationChange::Draft(text) => {
                    self.plugin_draft = Some(text.clone());
                    self.input.update(cx, |input, cx| input.set_text(&text, cx));
                }
                ConversationChange::Editing(Some(edit)) => {
                    // Editing drops the quote being answered.
                    if self.reply_to.take().is_some() {
                        self.emit(UiEvent::ReplyCancelled, cx);
                    }
                    self.draft_timer = None;
                    let text = edit.text.clone();
                    self.editing = Some(edit);
                    self.input.update(cx, |input, cx| input.set_text(&text, cx));
                    self.take_keyboard = true;
                }
                // Flux has left the mode itself on ↵, Esc or ×: a late `None` finds nothing to do
                // (and leaves the text the user may be typing).
                ConversationChange::Editing(None) => {
                    if self.editing.is_some() {
                        self.leave_editing(cx);
                    }
                }
                ConversationChange::Panel(content) => self.panel.set_content(content),
                ConversationChange::PanelPut((tab, items)) => self.panel.put(tab, items),
                ConversationChange::Pinned(spec) => self.pinned = spec,
                ConversationChange::Suggestions((text, items)) => {
                    self.set_suggestions(text, items, cx)
                }
                ConversationChange::ReplyKeyboard(keyboard) => {
                    self.set_reply_keyboard(keyboard, cx)
                }
            }
        }
        // The first fill opens at the "New messages" line.
        if !self.filled && !self.order.is_empty() {
            self.filled = true;
            if let Some(ix) = self.unread_from.as_ref().and_then(|id| self.position(id)) {
                self.list.scroll_to(ListOffset {
                    item_ix: ix,
                    offset_in_item: px(0.),
                });
            }
        }
        cx.notify();
    }

    /// The index of a message in the feed.
    pub(in crate::plugins::ui::conversation) fn position(&self, id: &str) -> Option<usize> {
        let message = self.messages.get(id)?;
        let key = (message.order, id);
        let ix = self
            .order
            .partition_point(|other| (self.messages[other].order, other.as_str()) < key);
        (self.order.get(ix).map(String::as_str) == Some(id)).then_some(ix)
    }

    /// Adds a message, or replaces the one with its id.
    fn put(&mut self, message: Message) {
        let id = message.id.clone();
        // A poll that came answered keeps nothing checked (part 5).
        if message
            .parts
            .iter()
            .any(|part| matches!(part, MessagePart::Poll(poll) if poll.answered))
        {
            self.polls.forget(&id);
        }
        if let Some(old) = self.messages.get(&id) {
            if *old == message {
                return;
            }
            // The selection stays while the texts it is in stay.
            if self
                .selection
                .as_ref()
                .is_some_and(|(selected, _)| *selected == id)
                && selectable_texts(old) != selectable_texts(&message)
            {
                self.selection = None;
            }
            if old.order == message.order {
                let same_layout = layout_same(old, &message);
                let code_changed = code_parts_changed(old, &message);
                let ix = self.position(&id);
                if code_changed {
                    self.code.retain(|(owner, _), _| *owner != id);
                }
                self.messages.insert(id, message);
                if !same_layout && let Some(ix) = ix {
                    self.remeasure(ix);
                }
                return;
            }
            self.remove(&id);
        }
        let key = (message.order, id.clone());
        let ix = self
            .order
            .partition_point(|other| (self.messages[other].order, other.clone()) < key);
        self.messages.insert(id.clone(), message);
        self.order.insert(ix, id);
        // gpui shifts the scroll by the items put above it: what is seen stays.
        self.list.splice(ix..ix, 1);
        // The neighbors' runs (the name, the avatar, the day's line) may change.
        if ix > 0 {
            self.remeasure(ix - 1);
        }
        if ix + 1 < self.order.len() {
            self.remeasure(ix + 1);
        }
    }

    fn remove(&mut self, id: &str) {
        let Some(ix) = self.position(id) else {
            return;
        };
        self.order.remove(ix);
        self.messages.remove(id);
        self.transcripts.remove(id);
        self.media.message_removed(id);
        self.polls.forget(id);
        if let Some(selecting) = self.selecting.as_mut() {
            selecting.forget(id);
        }
        if self
            .selection
            .as_ref()
            .is_some_and(|(selected, _)| selected == id)
        {
            self.selection = None;
        }
        self.code.retain(|(owner, _), _| owner != id);
        self.list.splice(ix..ix + 1, 0);
        if ix > 0 {
            self.remeasure(ix - 1);
        }
        if ix < self.order.len() {
            self.remeasure(ix);
        }
    }

    /// Lays every message out again (the column changed: selecting messages, initial viewport
    /// width); cached heights stay as estimates until re-measured so scrolling never jumps.
    pub(in crate::plugins::ui::conversation) fn remeasure_all(&self) {
        self.list.invalidate(0..self.list.item_count());
    }

    /// Lays a message out again on the next frame while keeping its cached height in the list
    /// until then so scrolling never skips past it or jumps.
    pub(in crate::plugins::ui::conversation) fn remeasure(&self, ix: usize) {
        self.list.invalidate(ix..ix + 1);
    }

    /// Scrolls to a message and marks it for a moment.
    pub(in crate::plugins::ui::conversation) fn reveal(&mut self, id: &str) {
        if let Some(ix) = self.position(id) {
            self.list.scroll_to_reveal_item(ix);
            self.revealed = Some((id.to_string(), Instant::now()));
        }
    }

    fn scroll_to_bottom(&mut self, cx: &mut Context<Self>) {
        self.list.scroll_to(ListOffset {
            item_ix: self.list.item_count(),
            offset_in_item: px(0.),
        });
        cx.notify();
    }

    // --- What is on screen ---

    /// After the feed is laid out: the messages on screen go to the plugin (coalesced), and an
    /// end in sight asks for more history.
    fn observe_sight(&mut self, cx: &mut Context<Self>) {
        let (viewport_width, first, last, top, bottom) = {
            let sight = self.sight.borrow();
            let Some(viewport) = sight.viewport else {
                return;
            };
            let seen = sight.drawn.iter().filter(|(_, bounds)| {
                bounds.bottom() > viewport.top() && bounds.top() < viewport.bottom()
            });
            let first = seen.clone().map(|(ix, _)| *ix).min();
            let last = seen.map(|(ix, _)| *ix).max();
            let top = sight.drawn.iter().map(|(ix, _)| *ix).min();
            let bottom = sight.drawn.iter().map(|(ix, _)| *ix).max();
            (f32::from(viewport.size.width), first, last, top, bottom)
        };
        if viewport_width > 0. {
            let column = (viewport_width.min(COLUMN_WIDTH) - 2. * COLUMN_PADDING).max(120.);
            if (column - self.last_column).abs() > 0.5 {
                self.last_column = column;
                self.remeasure_all();
                cx.notify();
            }
        }
        let count = self.order.len();
        if count == 0 {
            return;
        }
        // Ask for more history before the user hits the edge so new pages splice off-screen.
        if top.is_some_and(|top| top <= LOAD_AHEAD)
            && self.older == History::More
            && !self.asked_older
        {
            self.asked_older = true;
            self.emit(UiEvent::LoadOlder, cx);
        }
        if bottom.is_some_and(|bottom| bottom + LOAD_AHEAD + 1 >= count)
            && self.newer == History::More
            && !self.asked_newer
        {
            self.asked_newer = true;
            self.emit(UiEvent::LoadNewer, cx);
        }
        let at_bottom = last == Some(count - 1) && self.newer != History::More;
        if at_bottom != self.at_bottom {
            self.at_bottom = at_bottom;
            cx.notify();
        }
        let (Some(first), Some(last)) = (first, last) else {
            return;
        };
        // Only what the user can see counts as seen (it marks messages read): not in a window in
        // the background, not out of sight. The range goes again when they can see it.
        let active = self.sight.borrow().active;
        if !active || !self.shown {
            self.visible_sent = None;
            self.visible_timer = None;
            return;
        }
        let pair = (self.order[first].clone(), self.order[last].clone());
        if self.visible_sent.as_ref() == Some(&pair) {
            self.visible_timer = None;
            return;
        }
        let since = self.visible_at.map(|at| at.elapsed());
        if since.is_none_or(|since| since >= VISIBLE_EVERY) {
            self.send_visible(pair, cx);
        } else if self.visible_timer.is_none() {
            // The latest pair goes out when its turn comes (and once the scrolling settles).
            let wait = VISIBLE_EVERY - since.unwrap_or_default();
            self.visible_timer = Some(cx.spawn(async move |this, cx| {
                cx.background_executor().timer(wait).await;
                this.update(cx, |this, cx| {
                    this.visible_timer = None;
                    this.observe_sight(cx);
                })
                .ok();
            }));
        }
    }

    fn send_visible(&mut self, pair: (String, String), cx: &mut Context<Self>) {
        self.visible_at = Some(Instant::now());
        self.visible_sent = Some(pair.clone());
        self.visible_timer = None;
        self.emit(UiEvent::Visible(pair), cx);
    }

    // --- The field ---

    fn on_input(
        &mut self,
        _: Entity<PromptInput>,
        event: &PromptInputEvent,
        cx: &mut Context<Self>,
    ) {
        // The word at the caret may ask for suggestions (part 5).
        if matches!(
            event,
            PromptInputEvent::Changed | PromptInputEvent::SelectionChanged
        ) {
            self.update_suggestions(cx);
        }
        match event {
            PromptInputEvent::Changed => {
                let text = self.input.read(cx).text();
                // An edited message's text isn't the new message's draft.
                if self.editing.is_some() || self.plugin_draft.as_deref() == Some(text.as_str()) {
                    return;
                }
                self.plugin_draft = None;
                self.draft_timer = Some(cx.spawn(async move |this, cx| {
                    cx.background_executor().timer(DRAFT_DELAY).await;
                    this.update(cx, |this, cx| {
                        let text = this.input.read(cx).text();
                        this.emit(UiEvent::DraftChanged(text), cx);
                    })
                    .ok();
                }));
            }
            PromptInputEvent::ImagePasted(image) if self.takes_files() => {
                let image = image.clone();
                let saved = cx
                    .background_executor()
                    .spawn(async move { save_pasted(&image) });
                cx.spawn(async move |this, cx| {
                    if let Some(path) = saved.await {
                        this.update(cx, |this, cx| this.attach(vec![path], cx)).ok();
                    }
                })
                .detach();
            }
            PromptInputEvent::FilesPasted(paths) if self.takes_files() => {
                self.attach(paths.clone(), cx)
            }
            // ↑ in the empty field, as in the messengers: the plugin may answer with the user's
            // last message to edit.
            PromptInputEvent::UpWhenEmpty if self.editing.is_none() => {
                self.emit(UiEvent::EditLast, cx)
            }
            _ => {}
        }
    }

    /// The field takes files: its spec says so, and it isn't editing a message.
    fn takes_files(&self) -> bool {
        self.editing.is_none()
            && self
                .spec
                .composer
                .as_ref()
                .is_some_and(|composer| composer.attachments)
    }

    /// Files handed to the conversation: chips in the field, and pictures the plugin may show —
    /// the message it sends with them shows the photo from wherever it was.
    fn attach(&mut self, paths: Vec<PathBuf>, cx: &mut Context<Self>) {
        for path in paths {
            if path.is_file() && !self.attachments.contains(&path) {
                crate::plugins::images::grant(&self.plugin, &path, cx);
                self.attachments.push(path);
            }
        }
        cx.notify();
    }

    /// Leaves the editing of a message: the bar goes, the field is emptied (not echoed as a
    /// draft).
    fn leave_editing(&mut self, cx: &mut Context<Self>) {
        self.editing = None;
        self.draft_timer = None;
        self.plugin_draft = Some(String::new());
        self.input.update(cx, |input, cx| input.set_text("", cx));
        cx.notify();
    }

    /// Esc in the field: leaves the editing (`edit-cancelled`); otherwise Esc does what it does
    /// around the field.
    fn cancel_edit(&mut self, _: &CancelEdit, _: &mut Window, cx: &mut Context<Self>) {
        if self.editing.is_none() {
            cx.propagate();
            return;
        }
        self.leave_editing(cx);
        self.emit(UiEvent::EditCancelled, cx);
    }

    fn choose_files(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let paths = cx.prompt_for_paths(gpui::PathPromptOptions {
            files: true,
            directories: false,
            multiple: true,
            prompt: Some(tr("Attach").into()),
        });
        cx.spawn_in(window, async move |this, cx| {
            if let Ok(Ok(Some(paths))) = paths.await {
                this.update(cx, |this, cx| this.attach(paths, cx)).ok();
            }
        })
        .detach();
    }

    /// What is in the field now.
    fn composed(&mut self, cx: &mut Context<Self>) -> Composed {
        Composed {
            text: self.input.update(cx, |input, _| input.text_to_send()),
            files: self
                .attachments
                .iter()
                .map(|path| path.to_string_lossy().into_owned())
                .collect(),
            reply_to: self
                .reply_to
                .as_ref()
                .and_then(|quote| quote.message.clone()),
        }
    }

    fn send(&mut self, _: &Send, _: &mut Window, cx: &mut Context<Self>) {
        // Editing: the message's new text goes out, and the field is back to a new message.
        if let Some(edit) = self.editing.clone() {
            let text = self.input.update(cx, |input, _| input.text_to_send());
            self.leave_editing(cx);
            self.emit(UiEvent::Edited((edit.message, text)), cx);
            return;
        }
        self.send_composed(None, cx);
    }

    /// One of the field's other ways to send (part 5): as ↵, the option's id with it.
    fn send_with(&mut self, action: &SendWith, _: &mut Window, cx: &mut Context<Self>) {
        if self.editing.is_none() {
            self.send_composed(Some(action.option.clone()), cx);
        }
    }

    /// The field goes out — `composed`, or `composed-with` the option — and is empty again.
    fn send_composed(&mut self, option: Option<String>, cx: &mut Context<Self>) {
        let composed = self.composed(cx);
        // Messages to forward go with an empty field too (part 5).
        if composed.text.trim().is_empty() && composed.files.is_empty() && self.forwarding.is_none()
        {
            return;
        }
        self.emit(
            match option {
                Some(option) => UiEvent::ComposedWith((option, composed)),
                None => UiEvent::Composed(composed),
            },
            cx,
        );
        self.attachments.clear();
        self.reply_to = None;
        self.forwarding = None;
        self.draft_timer = None;
        self.plugin_draft = Some(String::new());
        self.input.update(cx, |input, cx| input.set_text("", cx));
        self.scroll_to_bottom(cx);
    }

    // --- Clicks ---

    fn click_quote(&mut self, message: &str, quoted: &str, cx: &mut Context<Self>) {
        if self.messages.contains_key(quoted) {
            self.reveal(quoted);
            cx.notify();
        } else {
            self.emit(
                UiEvent::QuoteClicked((message.to_string(), quoted.to_string())),
                cx,
            );
        }
    }

    /// A link of a message (its text, its preview): a web one opens in the browser — unless the
    /// plugin opens every link (`own-links`) —, any other goes to the plugin.
    fn click_link(&mut self, message: &str, link: &str, cx: &mut Context<Self>) {
        if is_web_link(link) && !self.spec.own_links {
            crate::base::links::open_url(link, cx);
        } else {
            self.emit(
                UiEvent::LinkClicked((message.to_string(), link.to_string())),
                cx,
            );
        }
    }

    /// A click on a picture: Flux's viewer with the conversation's pictures. One whose full size
    /// isn't there yet opens at once on what is there — its file, else its preview made as large
    /// as the picture and blurred — with a spinner, and the plugin downloads the full size
    /// (`part-clicked`): the viewer swaps to it when the message comes with it
    /// ([`Self::update_viewer`]). A video's (`play`) goes to the plugin: it plays it, and so does
    /// an advertisement's picture (part 5): it opens the sponsor's page.
    pub(in crate::plugins::ui::conversation) fn click_picture(
        &mut self,
        message: &str,
        part: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self
            .messages
            .get(message)
            .is_some_and(|message| message.sponsored.is_some())
        {
            return self.emit(UiEvent::PartClicked((message.to_string(), part as u32)), cx);
        }
        let mut pictures = Vec::new();
        let mut clicked = None;
        let mut preview = None;
        for id in &self.order {
            for (ix, spec) in self.messages[id].parts.iter().enumerate() {
                let spec = match spec {
                    MessagePart::Image(spec) | MessagePart::Sticker(spec) => spec,
                    // The downloaded videos and GIFs among them (part 4): the viewer plays them.
                    MessagePart::Video(video) if video.kind != VideoKind::Round => {
                        if let Some(path) = self.allowed_path(video.path.as_ref(), cx) {
                            let poster = self
                                .allowed_path(video.poster.path.as_ref(), cx)
                                .map(ImageSource::File);
                            pictures.push(MediaItem::Video(VideoItem {
                                path: Some(path),
                                poster,
                                duration: video.duration,
                                gif: video.kind == VideoKind::Gif,
                            }));
                        }
                        continue;
                    }
                    _ => continue,
                };
                if spec.play {
                    continue;
                }
                let this = id == message && ix == part;
                let full = self.allowed_path(spec.full.as_ref(), cx);
                let path = self.allowed_path(spec.path.as_ref(), cx);
                let source = match (full.clone().or(path.clone()), &spec.preview) {
                    (Some(path), _) => ImageSource::File(path),
                    (None, Some(bytes)) if this => {
                        preview = Some((bytes.clone(), spec.width, spec.height));
                        image_popup::conversation_picture(
                            pictures.len(),
                            "image/jpeg",
                            bytes.as_slice().into(),
                        )
                    }
                    _ => continue,
                };
                if this {
                    clicked = Some((pictures.len(), full.is_none(), path.is_some()));
                }
                pictures.push(MediaItem::Picture(source));
            }
        }
        let Some((index, waiting, shows_path)) = clicked else {
            return self.emit(UiEvent::PartClicked((message.to_string(), part as u32)), cx);
        };
        if waiting {
            self.emit(UiEvent::PartClicked((message.to_string(), part as u32)), cx);
        }
        let viewer = waiting.then(|| (message.to_string(), part, shows_path));
        let Some((bytes, width, height)) = preview else {
            return self.open_viewer(pictures, index, viewer, window, cx);
        };
        // Only the preview: made large and blurred off the window's thread, then the viewer opens.
        let blurred = cx
            .background_executor()
            .spawn(async move { blurred_preview(&bytes, width, height) });
        cx.spawn_in(window, async move |this, cx| {
            let blurred = blurred.await;
            this.update_in(cx, |this, window, cx| {
                if let Some(data) = blurred {
                    pictures[index] = MediaItem::Picture(image_popup::conversation_picture(
                        index,
                        "image/jpeg",
                        data.into(),
                    ));
                }
                this.open_viewer(pictures, index, viewer, window, cx)
            })
            .ok();
        })
        .detach();
    }

    /// Opens the viewer on the `index`th of `pictures` (and videos); `waiting` — that picture's
    /// full size is on the way (the message, the part, whether its file is shown): a spinner until
    /// it comes.
    fn open_viewer(
        &mut self,
        pictures: Vec<MediaItem>,
        index: usize,
        waiting: Option<(String, usize, bool)>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let popup = image_popup::show_media(pictures, index, window, cx);
        let Some((message, part, shows_path)) = waiting else {
            return;
        };
        if let Some(popup) = popup {
            popup.update(cx, |popup, cx| popup.set_loading(index, true, cx));
            self.viewer = Some(Viewer {
                popup: popup.downgrade(),
                message,
                part,
                index,
                shows_path,
            });
            // The full size may have come while the preview was made.
            self.update_viewer(cx);
        }
    }

    /// A picture's file the plugin may show.
    pub(in crate::plugins::ui::conversation) fn allowed_path(
        &self,
        path: Option<&String>,
        cx: &mut App,
    ) -> Option<PathBuf> {
        let path = PathBuf::from(path?);
        crate::plugins::images::allowed(&self.plugin, &path, cx).then_some(path)
    }

    /// Messages were put: the viewer waiting for a picture's full size swaps to it (to its file
    /// while the full size is still on the way).
    fn update_viewer(&mut self, cx: &mut Context<Self>) {
        let Some(viewer) = &self.viewer else {
            return;
        };
        let Some(popup) = viewer.popup.upgrade() else {
            self.viewer = None;
            return;
        };
        let spec = match self
            .messages
            .get(&viewer.message)
            .and_then(|message| message.parts.get(viewer.part))
        {
            Some(MessagePart::Image(spec) | MessagePart::Sticker(spec)) => spec.clone(),
            _ => return,
        };
        let index = viewer.index;
        if let Some(full) = self.allowed_path(spec.full.as_ref(), cx) {
            popup.update(cx, |popup, cx| {
                popup.replace_picture(index, ImageSource::File(full), cx);
                popup.set_loading(index, false, cx);
            });
            self.viewer = None;
        } else if !viewer.shows_path
            && let Some(path) = self.allowed_path(spec.path.as_ref(), cx)
        {
            popup.update(cx, |popup, cx| {
                popup.replace_picture(index, ImageSource::File(path), cx)
            });
            if let Some(viewer) = &mut self.viewer {
                viewer.shows_path = true;
            }
        }
    }

    fn click_file(&mut self, message: &str, part: usize, cx: &mut Context<Self>) {
        match self.part_path(message, part) {
            Some(path) => open_with_system(&path, cx),
            None => self.emit(UiEvent::PartClicked((message.to_string(), part as u32)), cx),
        }
    }

    /// The file of a downloaded picture or file part.
    fn part_path(&self, message: &str, part: usize) -> Option<PathBuf> {
        let path = match self.messages.get(message)?.parts.get(part)? {
            MessagePart::Image(spec) | MessagePart::Sticker(spec) => {
                spec.full.as_ref().or(spec.path.as_ref())
            }
            MessagePart::File(file) => file.path.as_ref(),
            _ => None,
        }?;
        let path = PathBuf::from(path);
        path.exists().then_some(path)
    }

    // --- The menu ---

    pub(in crate::plugins::ui::conversation) fn open_menu(
        &mut self,
        message: String,
        part: Option<usize>,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(found) = self.messages.get(&message) else {
            return;
        };
        let text = message_text(found);
        // A selection in this message: Copy Text copies it, an action quotes it.
        let quote = self.selected_quote(&message);
        let selected = self.selected_text(&message);
        // An advertisement's picture (part 5) isn't the user's to open or keep.
        let part = part
            .filter(|part| self.part_path(&message, *part).is_some())
            .or_else(|| {
                (0..found.parts.len()).find(|part| self.part_path(&message, *part).is_some())
            })
            .filter(|_| found.sponsored.is_none());
        let actions: Vec<RowAction> = self
            .spec
            .message_actions
            .iter()
            .filter(|action| offers(found, action))
            .cloned()
            .collect();
        let selectable = !self.spec.selection_actions.is_empty() && selecting::selectable(found);
        window.focus(&self.focus_handle);
        let menu = cx.new(|cx| {
            let mut menu = ContextMenu::new(window, cx);
            for action in &actions {
                menu = menu.entry(
                    action.label.clone().unwrap_or_else(|| action.id.clone()),
                    ChooseAction {
                        message: message.clone(),
                        action: action.id.clone(),
                        quote: quote.clone(),
                    },
                );
            }
            let copy = if selected.is_some() {
                tr("Copy Selected Text")
            } else {
                tr("Copy Text")
            };
            menu = menu.separator().entry_if(
                !text.is_empty(),
                copy,
                CopyText {
                    message: message.clone(),
                    selected,
                },
            );
            // Selecting messages (part 5), where the plugin has actions for them.
            if selectable {
                menu = menu.separator().entry(
                    tr("Select"),
                    SelectMessage {
                        message: message.clone(),
                    },
                );
            }
            if let Some(part) = part {
                menu = menu
                    .separator()
                    .entry(
                        tr("Open"),
                        OpenPart {
                            message: message.clone(),
                            part,
                        },
                    )
                    .entry(
                        if cfg!(target_os = "windows") {
                            tr("Show in Explorer")
                        } else {
                            tr("Show in Finder")
                        },
                        RevealPart {
                            message: message.clone(),
                            part,
                        },
                    )
                    .entry(
                        tr("Save As…"),
                        SavePartAs {
                            message: message.clone(),
                            part,
                        },
                    );
            }
            menu
        });
        self.show_menu(menu, position, window, cx);
    }

    /// Shows a menu at `position`, with the keyboard (taken from whoever has it now, and given
    /// back when the menu closes with it); it closes as menus do.
    fn show_menu(
        &mut self,
        menu: Entity<ContextMenu>,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let return_focus = window
            .focused(cx)
            .unwrap_or_else(|| self.focus_handle.clone());
        let focus = menu.focus_handle(cx);
        let subscriptions = [
            cx.subscribe_in(&menu, window, |this, menu, _: &DismissEvent, window, cx| {
                this.close_menu(menu, window, cx)
            }),
            cx.on_focus_out(&focus, window, {
                let menu = menu.clone();
                move |this, _, window, cx| this.close_menu(&menu, window, cx)
            }),
        ];
        window.focus(&focus);
        self.menu = Some(Menu {
            menu,
            position,
            return_focus,
            _subscriptions: subscriptions,
        });
        cx.notify();
    }

    /// The menu closed: the keyboard goes back where it was if the menu still had it (Esc; a
    /// chosen item has given it back already, a click elsewhere took it).
    fn close_menu(
        &mut self,
        menu: &Entity<ContextMenu>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.menu.as_ref().is_none_or(|open| open.menu != *menu) {
            return;
        }
        let had_focus = menu.focus_handle(cx).contains_focused(window, cx);
        if let Some(open) = self.menu.take()
            && had_focus
        {
            window.focus(&open.return_focus);
        }
        cx.notify();
    }

    fn choose_action(&mut self, action: &ChooseAction, _: &mut Window, cx: &mut Context<Self>) {
        self.choose(&action.message, &action.action, action.quote.clone(), cx);
    }

    /// A message's action: with the selected part of its text, a quoted one (API 0.5) — the
    /// selection has served then and goes.
    fn choose(
        &mut self,
        message: &str,
        action: &str,
        quote: Option<(String, u32)>,
        cx: &mut Context<Self>,
    ) {
        let (message, action) = (message.to_string(), action.to_string());
        match quote {
            Some((text, offset)) => {
                self.selection = None;
                cx.notify();
                self.emit(
                    UiEvent::MessageActionQuoted((message, action, text, offset)),
                    cx,
                )
            }
            None => self.emit(UiEvent::MessageAction((message, action)), cx),
        }
    }

    fn select_message(
        &mut self,
        action: &SelectMessage,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.start_selecting(&action.message, window, cx);
    }

    fn copy_text(&mut self, action: &CopyText, _: &mut Window, cx: &mut Context<Self>) {
        let text = match &action.selected {
            Some(selected) => Some(selected.clone()),
            None => self.messages.get(&action.message).map(message_text),
        };
        if let Some(text) = text {
            cx.write_to_clipboard(ClipboardItem::new_string(text));
        }
    }

    // --- Selecting a message's text ---

    /// The selection in `message`'s text: the stretch of the message's text it covers (see
    /// [`stretch`]), when it isn't empty.
    fn selection_in(&self, message: &str) -> Option<(String, std::ops::Range<usize>)> {
        let (selected, selection) = self.selection.as_ref()?;
        if selected != message || selection.is_empty() {
            return None;
        }
        let (start, end) = selection.range();
        let (text, range) = stretch(&selectable_texts(self.messages.get(message)?), start, end);
        (!range.is_empty()).then_some((text, range))
    }

    /// The selected part of `message`'s text, as copied.
    fn selected_text(&self, message: &str) -> Option<String> {
        self.selection_in(message)
            .map(|(text, range)| text[range].to_string())
    }

    /// The selected part of `message`'s text as a quote: the text without the white space around
    /// it, and where it starts in the message's text in UTF-16 code units.
    fn selected_quote(&self, message: &str) -> Option<(String, u32)> {
        let (text, range) = self.selection_in(message)?;
        quote(&text, range)
    }

    /// The mouse went down on a message: over its text a selection starts there (a double click
    /// takes the word, a triple one the part, ⇧ extends the selection), and the conversation takes
    /// the keyboard for ⌘C; over a picture or a file nothing starts.
    fn select_down(
        &mut self,
        message: &str,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let key = select_key(message);
        if !selection::in_text_rows(&self.drawn, key, event.position) {
            return;
        }
        let Some(point) = selection::point_at(&self.drawn, key, event.position) else {
            return;
        };
        let (anchor, head) = match event.click_count {
            2 => selection::word_at(&self.drawn, key, point),
            count if count >= 3 => selection::text_at(&self.drawn, key, point),
            _ => match self
                .selection
                .as_ref()
                .filter(|(selected, _)| event.modifiers.shift && selected == message)
            {
                Some((_, old)) => (old.anchor, point),
                None => (point, point),
            },
        };
        self.selection = Some((
            message.to_string(),
            Selection {
                entry: key,
                anchor,
                head,
                dragging: event.click_count <= 1,
            },
        ));
        window.focus(&self.focus_handle);
        cx.stop_propagation();
        cx.notify();
    }

    /// The mouse moved with the button down: a selection being dragged follows it (within its
    /// message, over the others and out of the feed too).
    pub(in crate::plugins::ui::conversation::view) fn drag_selection(
        &mut self,
        position: Point<Pixels>,
        cx: &mut Context<Self>,
    ) {
        let Some((_, selection)) = self.selection.as_mut() else {
            return;
        };
        if !selection.dragging {
            return;
        }
        if let Some(point) = selection::point_at(&self.drawn, selection.entry, position)
            && point != selection.head
        {
            selection.head = point;
            cx.notify();
        }
    }

    /// The button went up: the dragged selection stays; a click without a drag selects nothing.
    pub(in crate::plugins::ui::conversation::view) fn end_selection(
        &mut self,
        cx: &mut Context<Self>,
    ) {
        let Some((_, selection)) = self.selection.as_mut() else {
            return;
        };
        if !selection.dragging {
            return;
        }
        selection.dragging = false;
        if selection.is_empty() {
            self.selection = None;
        }
        cx.notify();
    }

    /// Part of `message`'s text is selected (a click that made it isn't a link's click).
    fn selects_in(&self, message: &str) -> bool {
        self.selection
            .as_ref()
            .is_some_and(|(selected, selection)| selected == message && !selection.is_empty())
    }

    fn copy_selection(&mut self, _: &CopySelection, _: &mut Window, cx: &mut Context<Self>) {
        let text = self
            .selection
            .as_ref()
            .and_then(|(message, _)| self.selected_text(message));
        match text {
            Some(text) => cx.write_to_clipboard(ClipboardItem::new_string(text)),
            None => cx.propagate(),
        }
    }

    fn clear_selection(&mut self, _: &ClearSelection, _: &mut Window, cx: &mut Context<Self>) {
        if self.selection.take().is_some() {
            cx.notify();
        } else if self.selecting.is_some() {
            self.end_selecting(cx);
        } else {
            cx.propagate();
        }
    }

    // --- The field's formatting (API 0.5) ---

    fn formatting(&self) -> bool {
        self.spec
            .composer
            .as_ref()
            .is_some_and(|composer| composer.formatting)
    }

    /// Puts `mark` around the field's selection (takes it away when it is there), or passes the
    /// key on when the field has no formatting.
    fn format(&mut self, mark: Mark, cx: &mut Context<Self>) {
        if !self.formatting() {
            return cx.propagate();
        }
        self.input.update(cx, |input, cx| {
            let edit = format_marks(&input.text(), input.selected_range(), mark);
            input.replace_selecting(edit.range, &edit.text, edit.selected, cx);
        });
    }

    /// ⌘K: asks the link's address, then the selection (or the address itself) becomes
    /// `[text](address)`.
    fn format_link(&mut self, _: &FormatLink, window: &mut Window, cx: &mut Context<Self>) {
        if !self.formatting() {
            return cx.propagate();
        }
        let Some(workspace) = window.root::<crate::workspace::Workspace>().flatten() else {
            return;
        };
        let selected = self.input.read(cx).selected_range();
        let input = self.input.downgrade();
        workspace.update(cx, |workspace, cx| {
            workspace.toggle_modal(window, cx, move |window, cx| {
                crate::base::input_dialog::InputDialog::new(tr("Link"), "https://", window, cx)
                    .confirm_label(tr("Insert"))
                    .validate(
                        |text, _, _| {
                            if text.is_empty() {
                                Err(tr("Enter an address").into())
                            } else {
                                Ok(())
                            }
                        },
                        cx,
                    )
                    .on_confirm(move |address, _, window, cx| {
                        input
                            .update(cx, |input, cx| {
                                let edit = link_marks(&input.text(), selected, &address);
                                input.replace_selecting(edit.range, &edit.text, edit.selected, cx);
                                window.focus(&input.focus_handle(cx));
                            })
                            .ok();
                    })
            })
        });
    }

    /// ⇧F10 in the field: its menu at the field's corner.
    fn show_field_menu(&mut self, _: &ShowFieldMenu, window: &mut Window, cx: &mut Context<Self>) {
        let position = match self.field_bounds.get() {
            Some(bounds) => bounds.origin + gpui::point(px(16.), px(12.)),
            None => window.mouse_position(),
        };
        self.open_field_menu(position, window, cx);
    }

    /// The field's menu: Cut, Copy, Paste, Select All, and Formatting when the field has it.
    fn open_field_menu(
        &mut self,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // The menu's actions go to the field.
        window.focus(&self.input.focus_handle(cx));
        let selected = self.input.read(cx).has_selection();
        let formatting = self.formatting();
        let menu = cx.new(|cx| {
            let menu = ContextMenu::new(window, cx)
                .entry_if(selected, tr("Cut"), crate::base::prompt_input::Cut)
                .entry_if(selected, tr("Copy"), crate::base::prompt_input::Copy)
                .entry(tr("Paste"), crate::base::prompt_input::Paste)
                .entry(tr("Select All"), crate::base::prompt_input::SelectAll);
            if !formatting {
                return menu;
            }
            menu.separator().submenu(tr("Formatting"), |submenu| {
                submenu
                    .entry(tr("Bold"), FormatBold)
                    .entry(tr("Italic"), FormatItalic)
                    .entry(tr("Strikethrough"), FormatStrikethrough)
                    .entry(tr("Spoiler"), FormatSpoiler)
                    .entry(tr("Monospace"), FormatMonospace)
                    .separator()
                    .entry(tr("Link…"), FormatLink)
            })
        });
        self.show_menu(menu, position, window, cx);
    }

    /// The Send button's menu (part 5): the field's other ways to send; none while it edits.
    fn open_send_menu(
        &mut self,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // The keyboard stays with the field, with a menu or without one.
        window.focus(&self.input.focus_handle(cx));
        let options = match &self.spec.composer {
            Some(composer) if self.editing.is_none() && !composer.send_options.is_empty() => {
                composer.send_options.clone()
            }
            _ => return,
        };
        let count = options.len();
        let menu = cx.new(|cx| {
            options
                .iter()
                .fold(ContextMenu::new(window, cx), |menu, option| {
                    menu.entry(
                        option.label.clone().unwrap_or_else(|| option.id.clone()),
                        SendWith {
                            option: option.id.clone(),
                        },
                    )
                })
        });
        // Above Send, its right edge at the button's (part 5), as a button's menu; at the click
        // before the button is drawn.
        let position = self.send_bounds.get().map_or(position, |send| {
            gpui::point(
                send.right() - px(crate::base::context_menu::MENU_MIN_WIDTH),
                send.top() - px(crate::base::popup::POPUP_GAP + ContextMenu::height_of(count)),
            )
        });
        self.show_menu(menu, position, window, cx);
    }

    fn open_part(&mut self, action: &OpenPart, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(path) = self.part_path(&action.message, action.part) {
            open_with_system(&path, cx);
        }
    }

    fn reveal_part(&mut self, action: &RevealPart, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(path) = self.part_path(&action.message, action.part) {
            reveal_path(&path, cx);
        }
    }

    fn save_part_as(&mut self, action: &SavePartAs, window: &mut Window, cx: &mut Context<Self>) {
        let Some(source) = self.part_path(&action.message, action.part) else {
            return;
        };
        let name = match self.messages[&action.message].parts.get(action.part) {
            Some(MessagePart::File(file)) => file.name.clone(),
            _ => source
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default(),
        };
        let directory = dirs_downloads();
        let target = cx.prompt_for_new_path(&directory, Some(&name));
        cx.spawn_in(window, async move |_, cx| {
            if let Ok(Ok(Some(target))) = target.await {
                let copied = cx
                    .background_executor()
                    .spawn(async move { std::fs::copy(&source, &target).map(|_| ()) })
                    .await;
                if let Err(error) = copied {
                    log::warn!("couldn't save a conversation's file: {error}");
                }
            }
        })
        .detach();
    }

    // --- Drawing ---

    /// The code block of a message part, highlighted in the background (plain until then).
    fn code_blocks(
        &mut self,
        message: &str,
        part: usize,
        code: &flux_plugin::api::ui::CodeBlock,
        cx: &mut Context<Self>,
    ) -> Vec<Block> {
        let key = (message.to_string(), part);
        if let Some(known) = self.code.get(&key)
            && known.text == code.text
        {
            return known.blocks.clone();
        }
        let block = CodeBlock {
            language: code
                .language
                .clone()
                .map(|language| language.to_lowercase()),
            text: code.text.trim_end_matches('\n').to_string(),
            highlights: Vec::new(),
        };
        let blocks = vec![Block::Code(block.clone())];
        let scopes = markdown::scopes(cx);
        let task_key = key.clone();
        let text = code.text.clone();
        let highlight = cx.spawn(async move |this, cx| {
            let highlighted = cx
                .background_executor()
                .spawn(async move {
                    let mut block = block;
                    markdown::highlight_code(&mut block, None, &scopes);
                    block
                })
                .await;
            this.update(cx, |this, cx| {
                if let Some(code) = this.code.get_mut(&task_key)
                    && code.text == text
                {
                    code.blocks = vec![Block::Code(highlighted)];
                    if let Some(ix) = this.position(&task_key.0) {
                        this.remeasure(ix);
                    }
                    cx.notify();
                }
            })
            .ok();
        });
        self.code.insert(
            key,
            Code {
                text: code.text.clone(),
                blocks: blocks.clone(),
                _highlight: highlight,
            },
        );
        blocks
    }

    fn render_item(
        &mut self,
        ix: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(id) = self.order.get(ix).cloned() else {
            return div().into_any_element();
        };
        // Code blocks first: they need `self` mutably (only the code parts are copied for that —
        // the item is drawn each frame something in the feed plays).
        let code_parts: Vec<(usize, flux_plugin::api::ui::CodeBlock)> = self.messages[&id]
            .parts
            .iter()
            .enumerate()
            .filter_map(|(part, kind)| match kind {
                MessagePart::Code(code) => Some((part, code.clone())),
                _ => None,
            })
            .collect();
        let codes: Vec<(usize, Vec<Block>)> = code_parts
            .into_iter()
            .map(|(part, code)| (part, self.code_blocks(&id, part, &code, cx)))
            .collect();
        let ui = Theme::ui(cx);
        let message = &self.messages[&id];
        let previous = ix
            .checked_sub(1)
            .and_then(|ix| self.order.get(ix))
            .map(|id| &self.messages[id]);
        let next = self.order.get(ix + 1).map(|id| &self.messages[id]);
        // The feed's width as of the last frame (the list's state is borrowed while it lays out).
        let width = self
            .sight
            .borrow()
            .viewport
            .map_or(0., |viewport| f32::from(viewport.size.width));
        let column = if width > 0. {
            (width.min(COLUMN_WIDTH) - 2. * COLUMN_PADDING).max(120.)
        } else {
            COLUMN_WIDTH - 2. * COLUMN_PADDING
        };
        let now = local_seconds(unix_now());
        let local = local_seconds(message.date);
        // An advertisement (part 5) follows the last post without a day's line of its own.
        let new_day = message.sponsored.is_none()
            && previous.is_none_or(|previous| {
                local_seconds(previous.date).div_euclid(86_400) != local.div_euclid(86_400)
            });
        let unread_line = self.unread_from.as_deref() == Some(id.as_str());
        let first_of_run = new_day || unread_line || previous.is_none_or(|p| !same_run(p, message));
        let last_of_run = next.is_none_or(|next| {
            !same_run(message, next)
                || local_seconds(next.date).div_euclid(86_400) != local.div_euclid(86_400)
                || self.unread_from.as_deref() == Some(next.id.as_str())
        });
        let marked = self
            .revealed
            .as_ref()
            .filter(|(revealed, at)| *revealed == id && at.elapsed() < REVEAL_MARK)
            .map(|(_, at)| at.elapsed().as_secs_f32() / REVEAL_MARK.as_secs_f32());
        if marked.is_some() {
            window.request_animation_frame();
        }
        // Selecting (part 5): the circle at the row's left edge takes room from the column.
        let selecting = self.selecting.is_some();
        let look = Look {
            ui,
            column: if selecting {
                column - selecting::CHECK_SPACE
            } else {
                column
            },
            first_of_run,
            last_of_run,
            marked,
        };
        let body = if let Some(MessagePart::Notice(spans)) = message.parts.first() {
            render_notice(spans, ui)
        } else {
            // The message's texts, selectable with the mouse.
            let select = Collect::new(
                select_key(&id),
                self.frame,
                self.selection.as_ref().map(|(_, selection)| selection),
                ui.selection,
                self.drawn.clone(),
            );
            self.render_message(message, &codes, &look, &select, window, cx)
        };
        let sight = self.sight.clone();
        let gap = if first_of_run { MESSAGE_GAP } else { RUN_GAP };
        // While selecting, the gap above goes into the row (no line of a day or of new messages
        // there): the tints of messages selected one after another make one band.
        let gap_in_row = selecting && !new_day && !unread_line;
        div()
            .id(SharedString::from(format!("fg-item-{id}")))
            .w_full()
            .flex()
            .flex_col()
            .items_center()
            .when(!gap_in_row, |item| item.pt(px(gap)))
            .when(ix + 1 == self.order.len(), |item| item.pb(px(MESSAGE_GAP)))
            .when(new_day, |item| item.child(day_divider(local, now, ui)))
            .when(unread_line, |item| item.child(unread_divider(column, ui)))
            .child({
                let body = div()
                    .w(px(look.column))
                    .on_children_prepainted(move |children, _, _| {
                        if let Some(bounds) = children.first() {
                            sight.borrow_mut().drawn.push((ix, *bounds));
                        }
                    })
                    .child(body)
                    .into_any_element();
                if selecting {
                    let top = if gap_in_row { gap } else { 0. };
                    self.render_selectable_row(&id, column, top, body, ui, cx)
                } else {
                    body
                }
            })
            .into_any_element()
    }

    fn render_message(
        &self,
        message: &Message,
        codes: &[(usize, Vec<Block>)],
        look: &Look,
        select: &Collect,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let ui = look.ui;
        let id = message.id.clone();
        let author_avatar = (!message.outgoing).then(|| {
            message
                .author
                .as_ref()
                .and_then(|author| author.avatar.clone())
        });
        let has_avatar_column = author_avatar.as_ref().is_some_and(Option::is_some);
        let room = look.column
            - if has_avatar_column {
                AVATAR_SIZE + AVATAR_GAP
            } else {
                0.
            };
        let bubble_width = (room * BUBBLE_SHARE).clamp(160., BUBBLE_WIDTH);
        let inner = bubble_width - 2. * BUBBLE_PADDING_X;
        // A sticker, or a round video message, alone goes without a bubble.
        let sticker_only = message.parts.len() == 1
            && match &message.parts[0] {
                MessagePart::Sticker(_) => true,
                MessagePart::Image(spec) => spec.shape == ImageShape::Circle,
                MessagePart::Video(spec) => spec.kind == VideoKind::Round,
                _ => false,
            }
            && message.reply.is_none();
        let mut content: Vec<AnyElement> = Vec::new();
        // The author's name on the first of a run, in a group.
        if !message.outgoing
            && (look.first_of_run || message.sponsored.is_some())
            && !sticker_only
            && let Some(author) = &message.author
            && (author.avatar.is_some() || message.sponsored.is_some())
        {
            content.push(
                div()
                    .text_size(px(theme::TEXT_SM))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme::avatar_color(author.color))
                    .truncate()
                    .child(author.name.clone())
                    .into_any_element(),
            );
        }
        // The forum topic it belongs to (part 5): its name in its color, on a faint pill of it
        // — readable on the accent bubble too.
        if let Some(topic) = &message.topic
            && !sticker_only
        {
            let color = theme::avatar_color(topic.color);
            content.push(
                div()
                    .flex()
                    .child(
                        div()
                            .min_w_0()
                            .px(px(6.))
                            .rounded(px(ui::RADIUS_XS))
                            .bg(UiColors::tint(color, 0.16))
                            .text_size(px(theme::TEXT_SM))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(color)
                            .truncate()
                            .child(topic.title.clone()),
                    )
                    .into_any_element(),
            );
        }
        if let Some(forwarded) = &message.forwarded {
            content.push(
                div()
                    .text_size(px(theme::TEXT_SM))
                    .text_color(ui.accent_text)
                    .truncate()
                    .child(trf("Forwarded from {0}", &[forwarded]))
                    .into_any_element(),
            );
        }
        if let Some(quote) = &message.reply {
            content.push(self.render_quote(&id, quote, ui, cx));
        }
        let mut parts = message.parts.iter().enumerate().peekable();
        let mut attached_transcript_button = false;
        while let Some((index, part)) = parts.next() {
            let element = match part {
                MessagePart::Text(spans) => self.render_rich(&id, index, spans, select, ui, cx),
                MessagePart::Quote(spans) => div()
                    .pl(px(8.))
                    .border_l_2()
                    .border_color(ui.accent)
                    .child(self.render_rich(&id, index, spans, select, ui, cx))
                    .into_any_element(),
                MessagePart::Code(_) => {
                    let blocks = codes
                        .iter()
                        .find(|(part, _)| *part == index)
                        .map(|(_, blocks)| blocks.clone())
                        .unwrap_or_default();
                    div()
                        .min_w_0()
                        .text_size(px(TEXT_SIZE))
                        .cursor_text()
                        .child(markdown::render_with_selection(
                            &blocks,
                            ui.foreground,
                            Theme::get(cx),
                            select,
                        ))
                        .into_any_element()
                }
                MessagePart::Image(spec) => {
                    // Pictures in a row make an album.
                    let mut album = vec![(index, spec.clone())];
                    while let Some((next, MessagePart::Image(spec))) = parts.peek() {
                        album.push((*next, spec.clone()));
                        parts.next();
                    }
                    self.render_album(&id, &album, inner, window, cx)
                }
                MessagePart::Sticker(spec) => {
                    let size = fit(spec.width, spec.height, STICKER_SIZE, STICKER_SIZE);
                    match spec.animation {
                        Some(_) => self
                            .media
                            .render_sticker(&id, index, spec, size, window, cx),
                        None => self.render_picture_part(&id, index, spec, size, window, cx),
                    }
                }
                MessagePart::Voice(spec) => {
                    let outgoing = message.outgoing;
                    let button = if !attached_transcript_button {
                        let rendered = self.render_transcript_button(&id, false, ui, cx);
                        attached_transcript_button = rendered.is_some();
                        rendered
                    } else {
                        None
                    };
                    self.media
                        .render_voice(&id, index, spec, outgoing, inner, button, window, cx)
                }
                MessagePart::Video(spec) => {
                    let button = if spec.kind == VideoKind::Round && !attached_transcript_button {
                        let rendered = self.render_transcript_button(&id, true, ui, cx);
                        attached_transcript_button = rendered.is_some();
                        rendered
                    } else {
                        None
                    };
                    self.media
                        .render_video(&id, index, spec, inner, button, window, cx)
                }
                MessagePart::File(file) => self.render_file(&id, index, file, ui, cx),
                MessagePart::Link(preview) => {
                    self.render_link_preview(&id, index, preview, inner, window, cx)
                }
                MessagePart::Placeholder(placeholder) => {
                    let id = id.clone();
                    div()
                        .id(("fg-placeholder", index))
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .text_color(ui.text_muted)
                        .cursor_pointer()
                        .children(
                            placeholder
                                .icon
                                .as_deref()
                                .and_then(|name| plugin_icon(&self.plugin, name, &ui))
                                .map(|icon| icon.render(ui.text_muted)),
                        )
                        .child(placeholder.text.clone())
                        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                            this.emit(UiEvent::PartClicked((id.clone(), index as u32)), cx)
                        }))
                        .into_any_element()
                }
                MessagePart::Notice(spans) => render_notice(spans, ui),
                MessagePart::Poll(spec) => self.render_poll(&id, index, spec, ui, cx),
            };
            content.push(element);
        }
        let sponsor_color = message
            .sponsored
            .as_ref()
            .and(message.author.as_ref())
            .map(|author| theme::avatar_color(author.color));
        let (background, border) = if message.outgoing {
            (
                UiColors::tint(ui.accent, 0.2),
                UiColors::tint(ui.accent, 0.22),
            )
        } else if let Some(color) = sponsor_color {
            // An advertisement (part 5): tinted in the sponsor's color, as Telegram's apps do.
            (UiColors::tint(color, 0.08), UiColors::tint(color, 0.3))
        } else {
            (
                UiColors::tint(ui.foreground, 0.05),
                UiColors::tint(ui.foreground, 0.063),
            )
        };
        let transcript_inside = (!sticker_only)
            .then(|| {
                self.render_transcript(
                    &id,
                    false,
                    !attached_transcript_button,
                    inner,
                    background,
                    border,
                    ui,
                    cx,
                )
            })
            .flatten();
        if let Some(transcript) = transcript_inside {
            content.push(transcript);
        }
        if !message.reactions.is_empty() {
            content.push(self.render_reaction_chips(message, ui, cx));
        }
        let transcript_below = sticker_only
            .then(|| {
                self.render_transcript(
                    &id,
                    true,
                    !attached_transcript_button,
                    inner.min(280.),
                    background,
                    border,
                    ui,
                    cx,
                )
            })
            .flatten();
        let meta = render_meta(message, sticker_only, ui);
        let tail = look.last_of_run;
        let corner = |side_is_tail: bool| {
            if side_is_tail && tail {
                px(TAIL_RADIUS)
            } else {
                px(BUBBLE_RADIUS)
            }
        };
        let (menu_id, select_id) = (id.clone(), id.clone());
        let bubble_width = natural_width(message, inner, ui, window) + 2. * BUBBLE_PADDING_X + 2.;
        let bubble = if sticker_only {
            div()
                .flex()
                .flex_col()
                .gap(px(4.))
                .when(message.outgoing, |bubble| bubble.items_end())
                .children(content)
                .children(transcript_below)
                .child(meta)
        } else {
            div()
                // A definite width — the content's own, up to the bubble's — so wrapped text is
                // laid out at the width it is drawn at.
                .w(px(bubble_width))
                .min_w_0()
                .px(px(BUBBLE_PADDING_X))
                .pt(px(BUBBLE_PADDING_Y))
                .pb(px(BUBBLE_PADDING_Y - 1.))
                .flex()
                .flex_col()
                .gap(px(4.))
                .bg(background)
                .border_1()
                .border_color(border)
                .rounded_tl(px(BUBBLE_RADIUS))
                .rounded_tr(px(BUBBLE_RADIUS))
                .rounded_bl(corner(!message.outgoing))
                .rounded_br(corner(message.outgoing))
                .children(content)
                .child(meta)
        }
        .when_some(look.marked, |bubble, done| {
            bubble.shadow(vec![gpui::BoxShadow {
                color: UiColors::tint(ui.accent, 0.6 * (1. - done)),
                offset: gpui::point(px(0.), px(0.)),
                blur_radius: px(0.),
                spread_radius: px(3.),
            }])
        })
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                this.select_down(&select_id, event, window, cx)
            }),
        )
        .on_mouse_down(
            MouseButton::Right,
            cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                cx.stop_propagation();
                this.open_menu(menu_id.clone(), None, event.position, window, cx)
            }),
        );
        // The buttons under it (part 5), as wide as the bubble.
        let bubble = if message.keyboard.is_empty() {
            bubble.into_any_element()
        } else {
            div()
                .flex()
                .flex_col()
                .gap(px(4.))
                .when(message.outgoing, |column| column.items_end())
                .child(bubble)
                .child(self.render_keyboard(&id, &message.keyboard, bubble_width, ui, cx))
                .into_any_element()
        };
        // Not while selecting messages (part 5): a click selects.
        let hover_bar = self
            .selecting
            .is_none()
            .then(|| self.render_hover_bar(&id, ui, cx))
            .flatten();
        let row = div().w_full().flex().items_end().group("fg-message");
        if message.outgoing {
            row.justify_end()
                .children(hover_bar)
                .child(bubble)
                .into_any_element()
        } else {
            let avatar = match author_avatar.flatten() {
                // By the bubble's foot, over the buttons under it (part 5).
                Some(avatar) if look.last_of_run => Some(
                    div()
                        .flex_none()
                        .mb(px(keyboard::height(message.keyboard.len())))
                        .child(render_avatar(
                            &avatar,
                            AVATAR_SIZE,
                            &self.plugin,
                            cx.entity_id(),
                            window,
                            cx,
                        ))
                        .into_any_element(),
                ),
                Some(_) => Some(div().flex_none().w(px(AVATAR_SIZE)).into_any_element()),
                None => None,
            };
            row.gap(px(AVATAR_GAP))
                .children(avatar)
                .child(bubble)
                .children(hover_bar)
                .into_any_element()
        }
    }

    /// Renders the compact `→A` / `⌃` icon button tucked beside a voice waveform or at the corner
    /// of a round video message (API 0.10).
    fn render_transcript_button(
        &self,
        id: &str,
        floating: bool,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let entry = self.transcripts.get(id)?;
        let (glyph, fg, bg, hover_bg, border_color, tooltip, clickable) = match entry.state {
            TranscriptState::Idle => (
                IconName::Transcribe,
                ui.accent_text,
                if floating {
                    ui.elevated
                } else {
                    UiColors::tint(ui.accent, 0.14)
                },
                if floating {
                    ui.hover
                } else {
                    UiColors::tint(ui.accent, 0.24)
                },
                floating.then_some(ui.elevated_border),
                tr("Convert to text").to_string(),
                true,
            ),
            TranscriptState::Pending => (
                IconName::Transcribe,
                ui.text_muted.opacity(0.6),
                if floating {
                    ui.elevated
                } else {
                    UiColors::tint(ui.foreground, 0.06)
                },
                if floating {
                    ui.elevated
                } else {
                    UiColors::tint(ui.foreground, 0.06)
                },
                Some(if floating {
                    ui.accent
                } else {
                    UiColors::tint(ui.accent, 0.55)
                }),
                tr("Transcribing…").to_string(),
                false,
            ),
            TranscriptState::Failed => {
                let detail = entry
                    .text
                    .clone()
                    .filter(|t| !t.trim().is_empty())
                    .unwrap_or_else(|| tr("Retry").to_string());
                (
                    IconName::Transcribe,
                    ui.error,
                    if floating {
                        ui.elevated
                    } else {
                        UiColors::tint(ui.error, 0.14)
                    },
                    if floating {
                        UiColors::tint(ui.error, 0.16)
                    } else {
                        UiColors::tint(ui.error, 0.24)
                    },
                    floating.then_some(ui.error),
                    detail,
                    true,
                )
            }
            TranscriptState::Ready if entry.collapsed => (
                IconName::Transcribe,
                ui.accent_text,
                if floating {
                    ui.elevated
                } else {
                    UiColors::tint(ui.foreground, 0.07)
                },
                if floating {
                    ui.hover
                } else {
                    UiColors::tint(ui.foreground, 0.13)
                },
                floating.then_some(ui.elevated_border),
                tr("Show text").to_string(),
                true,
            ),
            TranscriptState::Ready => (
                IconName::ChevronUp,
                ui.accent_text,
                if floating {
                    ui.elevated
                } else {
                    UiColors::tint(ui.accent, 0.14)
                },
                if floating {
                    ui.hover
                } else {
                    UiColors::tint(ui.accent, 0.24)
                },
                floating.then_some(ui.elevated_border),
                tr("Hide text").to_string(),
                true,
            ),
        };

        let msg_id = id.to_string();
        let action = entry.action.clone();
        let state = entry.state;
        let button = div()
            .id(SharedString::from(format!("fg-tr-btn-{id}")))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .size(px(if floating { 28. } else { 26. }))
            .map(|el| {
                if floating {
                    el.rounded_full().shadow_sm()
                } else {
                    el.rounded(px(ui::RADIUS_SM))
                }
            })
            .bg(bg)
            .when_some(border_color, |el, color| el.border_1().border_color(color))
            .when(clickable, |el| {
                el.cursor_pointer().hover(move |style| style.bg(hover_bg))
            })
            .tooltip(ui::tooltip(tooltip, None))
            .child(if state == TranscriptState::Pending {
                ui::pulse_dot(
                    SharedString::from(format!("fg-tr-busy-{id}")),
                    7.,
                    ui.accent_text,
                )
            } else {
                icon(glyph, fg).size(px(14.)).into_any_element()
            })
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                cx.stop_propagation();
                match state {
                    TranscriptState::Idle | TranscriptState::Failed => {
                        this.emit(UiEvent::MessageAction((msg_id.clone(), action.clone())), cx);
                    }
                    TranscriptState::Ready => {
                        this.toggle_transcript(&msg_id, cx);
                    }
                    TranscriptState::Pending => {}
                }
            }));
        Some(button.into_any_element())
    }

    /// Renders the expanded transcript text block (or a fallback `→A` button if no voice/round
    /// part was present to host it) (API 0.10).
    #[allow(clippy::too_many_arguments)]
    fn render_transcript(
        &self,
        id: &str,
        standalone_card: bool,
        fallback_button: bool,
        max_width: f32,
        card_bg: Hsla,
        card_border: Hsla,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let entry = self.transcripts.get(id)?;
        if entry.state != TranscriptState::Ready || entry.collapsed {
            return fallback_button
                .then(|| self.render_transcript_button(id, false, ui, cx))
                .flatten()
                .map(|button| div().pt(px(2.)).flex().child(button).into_any_element());
        }

        let text = entry.text.clone().unwrap_or_default();
        let copy_text = text.clone();
        let copy_button = div()
            .id(SharedString::from(format!("fg-tr-copy-{id}")))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .size(px(20.))
            .rounded(px(ui::RADIUS_XS))
            .hover(|style| style.bg(UiColors::tint(ui.foreground, 0.08)))
            .cursor_pointer()
            .tooltip(ui::tooltip(tr("Copy"), None))
            .child(icon(IconName::Copy, ui.text_muted).size(px(12.)))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(move |_, _, cx| {
                cx.stop_propagation();
                cx.write_to_clipboard(ClipboardItem::new_string(copy_text.clone()));
            });

        let row = div()
            .min_w_0()
            .flex()
            .items_start()
            .gap(px(6.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_size(px(TEXT_SIZE - 0.5))
                    .line_height(relative(1.38))
                    .text_color(ui.foreground)
                    .child(text),
            )
            .child(copy_button);

        if standalone_card {
            Some(
                div()
                    .w(px(max_width.max(180.)))
                    .min_w_0()
                    .px(px(BUBBLE_PADDING_X))
                    .py(px(7.))
                    .bg(card_bg)
                    .border_1()
                    .border_color(card_border)
                    .rounded(px(BUBBLE_RADIUS))
                    .child(row)
                    .into_any_element(),
            )
        } else {
            Some(
                div()
                    .min_w_0()
                    .mt(px(4.))
                    .pt(px(5.))
                    .border_t_1()
                    .border_color(ui.divider)
                    .child(row)
                    .into_any_element(),
            )
        }
    }

    /// The plugin's actions with icons, over the hovered message.
    fn render_hover_bar(
        &self,
        id: &str,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let message = self.messages.get(id)?;
        let actions: Vec<&RowAction> = self
            .spec
            .message_actions
            .iter()
            .filter(|action| action.icon.is_some() && offers(message, action))
            .collect();
        // The ☺ of the reactions the user may put (part 5), first.
        let react = self.render_react_button(message, ui, cx);
        if actions.is_empty() && react.is_none() {
            return None;
        }
        Some(
            div()
                .flex_none()
                .flex()
                .gap(px(2.))
                .mb(px(2.))
                .opacity(0.)
                .group_hover("fg-message", |style| style.opacity(1.))
                // A press here keeps the selection: the action quotes it.
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .children(react)
                .children(actions.into_iter().map(|action| {
                    let name = action.icon.clone().unwrap_or_default();
                    let glyph = plugin_icon(&self.plugin, &name, &ui);
                    let (message, action_id) = (id.to_string(), action.id.clone());
                    let tooltip = action
                        .tooltip
                        .clone()
                        .or_else(|| action.label.clone())
                        .unwrap_or_default();
                    div()
                        .id(SharedString::from(format!("fg-act-{id}-{}", action.id)))
                        .size(px(24.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(px(ui::RADIUS_SM))
                        .hover(|style| style.bg(ui.hover))
                        .children(glyph.map(|glyph| glyph.render(ui.text_muted)))
                        .tooltip(ui::tooltip(tooltip, None))
                        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                            cx.stop_propagation();
                            let quote = this.selected_quote(&message);
                            this.choose(&message, &action_id, quote, cx)
                        }))
                }))
                .into_any_element(),
        )
    }

    fn render_quote(
        &self,
        message: &str,
        quote: &MessageQuote,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let color = theme::avatar_color(quote.color);
        let (message, quoted) = (message.to_string(), quote.message.clone());
        quote_block(quote, color, ui)
            .id(SharedString::from(format!("fg-quote-{message}")))
            .when_some(quoted, |block, quoted| {
                block
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.click_quote(&message, &quoted, cx)
                    }))
            })
            .into_any_element()
    }

    /// Styled text with links and spoilers: a click on a link opens it, on a spoiler lifts it —
    /// a click, not a drag that selects (`select` marks the selection in it and records where it
    /// was laid out).
    fn render_rich(
        &self,
        message: &str,
        part: usize,
        spans: &[RichSpan],
        select: &Collect,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let open = self.open_spoilers.contains(&(message.to_string(), part));
        let (text, runs, links, spoilers) = rich_runs(spans, open, ui);
        let (index, runs) = select.text(&text, runs, Joint::Line, None);
        let addresses = shown_addresses(&text, &links);
        let mut clickable: Vec<std::ops::Range<usize>> = Vec::new();
        let mut targets: Vec<Option<String>> = Vec::new();
        for (range, link) in links {
            clickable.push(range);
            targets.push(Some(link));
        }
        if !open {
            for range in spoilers {
                clickable.push(range);
                targets.push(None);
            }
        }
        let styled = StyledText::new(text)
            .with_default_highlights(&gpui::TextStyle::default(), Vec::new())
            .with_runs(runs);
        let layout = styled.layout().clone();
        let weak = cx.entity().downgrade();
        let message = message.to_string();
        let element = div()
            .text_size(px(TEXT_SIZE))
            .line_height(px(LINE_HEIGHT))
            .cursor_text()
            .child(
                InteractiveText::new(
                    SharedString::from(format!("fg-text-{message}-{part}")),
                    styled,
                )
                .on_click(clickable, move |index, _, cx| {
                    let target = targets.get(index).cloned().flatten();
                    weak.update(cx, |this, cx| {
                        // The press selected (a drag, a double click): not a click on the link.
                        if this.selects_in(&message) {
                            return;
                        }
                        match target {
                            Some(link) => this.click_link(&message, &link, cx),
                            None => {
                                this.open_spoilers.insert((message.clone(), part));
                                cx.notify();
                            }
                        }
                    })
                    .ok();
                })
                // A text link's address, on hover (part 5): where it really goes.
                .tooltip(move |index, _, cx| {
                    let (_, url) = addresses.iter().find(|(range, _)| range.contains(&index))?;
                    Some(crate::base::links::url_tooltip(url, cx))
                }),
            )
            .into_any_element();
        select.wrap(index, &layout, element)
    }

    fn render_album(
        &self,
        message: &str,
        album: &[(usize, ImageSpec)],
        inner: f32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        if let [(part, spec)] = album {
            let size = fit(
                spec.width,
                spec.height,
                inner.min(PHOTO_WIDTH),
                PHOTO_HEIGHT,
            );
            return self.render_picture_part(message, *part, spec, size, window, cx);
        }
        // Two or three in a row, squares cut from the pictures.
        let columns = if album.len() == 2 || album.len() == 4 {
            2
        } else {
            3
        };
        let width = inner.min(PHOTO_WIDTH);
        let side = (width - ALBUM_GAP * (columns - 1) as f32) / columns as f32;
        div()
            .w(px(width))
            .flex()
            .flex_wrap()
            .gap(px(ALBUM_GAP))
            .children(album.iter().map(|(part, spec)| {
                self.render_picture_part(message, *part, spec, (side, side), window, cx)
            }))
            .into_any_element()
    }

    fn render_picture_part(
        &self,
        message: &str,
        part: usize,
        spec: &ImageSpec,
        size: (f32, f32),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let picture = render_picture(spec, size, &self.plugin, cx.entity_id(), window, cx);
        let (click_message, menu_message) = (message.to_string(), message.to_string());
        div()
            .id(SharedString::from(format!("fg-pic-{message}-{part}")))
            .flex_none()
            .cursor_pointer()
            .child(picture)
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                this.click_picture(&click_message, part, window, cx)
            }))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    this.open_menu(menu_message.clone(), Some(part), event.position, window, cx)
                }),
            )
            .into_any_element()
    }

    fn render_file(
        &self,
        message: &str,
        part: usize,
        file: &FileSpec,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let downloaded = file.path.is_some();
        let glyph = if downloaded {
            crate::base::icons::file_icon(&file.name, &ui)
                .render()
                .into_any_element()
        } else {
            icon(IconName::Download, ui.accent_text).into_any_element()
        };
        let size = match file.progress {
            Some(done) => format!(
                "{} / {}",
                file_size((file.size as f64 * f64::from(done.clamp(0., 1.))) as u64),
                file_size(file.size)
            ),
            None => file_size(file.size),
        };
        let (click_message, menu_message) = (message.to_string(), message.to_string());
        div()
            .id(SharedString::from(format!("fg-file-{message}-{part}")))
            .flex()
            .items_center()
            .gap(px(11.))
            .py(px(3.))
            .cursor_pointer()
            .child(
                div()
                    .flex_none()
                    .size(px(FILE_ICON))
                    .rounded_full()
                    .bg(ui.accent_soft)
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(glyph),
            )
            .child(
                div()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .truncate()
                            .font_weight(FontWeight::MEDIUM)
                            .child(file.name.clone()),
                    )
                    .child(
                        div()
                            .text_size(px(theme::TEXT_SM))
                            .text_color(ui.text_muted)
                            .child(size),
                    )
                    .when_some(file.progress, |column, done| {
                        column.child(
                            div()
                                .mt(px(3.))
                                .w(px(140.))
                                .h(px(3.))
                                .rounded_full()
                                .bg(UiColors::tint(ui.foreground, 0.12))
                                .child(
                                    div()
                                        .h_full()
                                        .rounded_full()
                                        .bg(ui.accent)
                                        .w(relative(done.clamp(0., 1.))),
                                ),
                        )
                    }),
            )
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.click_file(&click_message, part, cx)
            }))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    this.open_menu(menu_message.clone(), Some(part), event.position, window, cx)
                }),
            )
            .into_any_element()
    }

    fn render_link_preview(
        &self,
        message: &str,
        part: usize,
        preview: &LinkPreview,
        inner: f32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let ui = Theme::ui(cx);
        let url = preview.url.clone();
        let message_id = message.to_string();
        div()
            .id(SharedString::from(format!("fg-link-{message}-{part}")))
            .pl(px(8.))
            .py(px(2.))
            .border_l_2()
            .border_color(ui.accent)
            .flex()
            .flex_col()
            .gap(px(2.))
            .cursor_pointer()
            .text_size(px(theme::TEXT_SM))
            .children(preview.site.clone().map(|site| {
                div()
                    .text_color(ui.accent_text)
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(site)
            }))
            .children(
                preview
                    .title
                    .clone()
                    .map(|title| div().font_weight(FontWeight::SEMIBOLD).child(title)),
            )
            .children(
                preview
                    .description
                    .clone()
                    .map(|text| div().text_color(ui.text_muted).child(text)),
            )
            .children(preview.image.as_ref().map(|spec| {
                let size = fit(
                    spec.width,
                    spec.height,
                    (inner - 10.).min(PHOTO_WIDTH),
                    220.,
                );
                div().mt(px(4.)).child(render_picture(
                    spec,
                    size,
                    &self.plugin,
                    cx.entity_id(),
                    window,
                    cx,
                ))
            }))
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.click_link(&message_id, &url, cx)
            }))
            .into_any_element()
    }

    fn render_composer(&self, window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let composer = self.spec.composer.as_ref()?;
        let ui = Theme::ui(cx);
        let focused = self.input.focus_handle(cx).is_focused(window);
        let editing = self.editing.is_some();
        // Over the field: the message being edited, the quote being answered, or the messages to
        // forward (part 5).
        let bar = match (&self.editing, &self.reply_to) {
            (None, None) => self.forwarding.as_ref().map(|forward| {
                field_bar(
                    IconName::Forward,
                    quote_block(forward, ui.accent_text, ui),
                    ui::icon_button("fg-forward-cancel", IconName::Close, ui).on_click(
                        cx.listener(|this, _: &ClickEvent, _, cx| {
                            this.forwarding = None;
                            this.emit(UiEvent::ForwardCancelled, cx);
                            cx.notify();
                        }),
                    ),
                    ui,
                )
            }),
            (Some(edit), _) => Some(field_bar(
                IconName::Pencil,
                quote_lines(
                    tr("Editing").into(),
                    // As the field shows it: the formatting's marks left out.
                    &if self.formatting() {
                        markup::shown(&edit.text)
                    } else {
                        edit.text.clone()
                    },
                    ui.accent_text,
                    ui,
                ),
                ui::icon_button("fg-edit-cancel", IconName::Close, ui).on_click(cx.listener(
                    |this, _: &ClickEvent, _, cx| {
                        this.leave_editing(cx);
                        this.emit(UiEvent::EditCancelled, cx);
                    },
                )),
                ui,
            )),
            (None, Some(quote)) => Some(field_bar(
                IconName::ArrowLeft,
                quote_block(quote, theme::avatar_color(quote.color), ui),
                ui::icon_button("fg-reply-cancel", IconName::Close, ui).on_click(cx.listener(
                    |this, _: &ClickEvent, _, cx| {
                        this.reply_to = None;
                        this.emit(UiEvent::ReplyCancelled, cx);
                        cx.notify();
                    },
                )),
                ui,
            )),
        };
        // A picture file's chip shows its thumbnail, decoded off the window's thread.
        let thumbnail_side = (CHIP_THUMBNAIL * window.scale_factor()).ceil() as u32;
        let chips =
            (!self.attachments.is_empty() && !editing).then(|| {
                div().flex().flex_wrap().gap(px(6.)).children(
                    self.attachments.iter().enumerate().map(|(index, path)| {
                        let name = path
                            .file_name()
                            .map(|name| name.to_string_lossy().into_owned())
                            .unwrap_or_default();
                        let thumbnail = is_picture(path)
                            .then(|| {
                                crate::plugins::images::file(
                                    path,
                                    thumbnail_side,
                                    thumbnail_side,
                                    cx.entity_id(),
                                    cx,
                                )
                            })
                            .flatten();
                        let shows_thumbnail = thumbnail.is_some();
                        let glyph = match thumbnail {
                            Some(image) => img(image)
                                .flex_none()
                                .size(px(CHIP_THUMBNAIL))
                                .rounded(px(ui::RADIUS_XS))
                                .object_fit(ObjectFit::Cover)
                                .into_any_element(),
                            None => crate::base::icons::file_icon(&name, &ui)
                                .render()
                                .into_any_element(),
                        };
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .h(px(24.))
                            .pl(px(if shows_thumbnail { 3. } else { 8. }))
                            .pr(px(4.))
                            .rounded(px(ui::RADIUS_SM))
                            .bg(UiColors::tint(ui.foreground, 0.05))
                            .border_1()
                            .border_color(ui.divider)
                            .text_size(px(theme::TEXT_SM))
                            .child(glyph)
                            .child(div().max_w(px(220.)).truncate().child(name))
                            .child(
                                ui::icon_button(("fg-chip-remove", index), IconName::Close, ui)
                                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                        if index < this.attachments.len() {
                                            this.attachments.remove(index);
                                        }
                                        cx.notify();
                                    })),
                            )
                    }),
                )
            });
        // The ☺ button of the field's panel (part 4), with the panel while it is open.
        let panel_button = (!composer.panel.is_empty())
            .then(|| self.render_panel_button(&composer.panel, window, cx));
        // The ⌨ of a bot's keyboard (part 5): shows and hides it.
        let keyboard_button =
            keyboard::reply_keyboard_shows(self.reply_keyboard.as_ref(), self.keyboard_open)
                .1
                .then(|| {
                    ui::toggle_button("fg-keyboard", IconName::Keyboard, self.keyboard_open, ui)
                        .tooltip(ui::tooltip(
                            if self.keyboard_open {
                                tr("Hide the Bot's Keyboard")
                            } else {
                                tr("Show the Bot's Keyboard")
                            },
                            None,
                        ))
                        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                            this.keyboard_open = !this.keyboard_open;
                            cx.notify();
                        }))
                });
        let actions = composer.actions.iter().map(|action| {
            let action_id = action.id.clone();
            let label = action.label.clone().unwrap_or_default();
            let glyph = action
                .icon
                .as_deref()
                .and_then(|name| plugin_icon(&self.plugin, name, &ui));
            div()
                .id(SharedString::from(format!("fg-composer-{}", action.id)))
                .flex_none()
                .flex()
                .items_center()
                .gap(px(6.))
                .h(px(28.))
                .px(px(8.))
                .rounded(px(ui::RADIUS_SM))
                .text_size(px(theme::TEXT_SM))
                .hover(|style| style.bg(ui.hover))
                // The neutral tone of the field's other buttons (part 5).
                .children(glyph.map(|glyph| glyph.render(ui.text_muted)))
                .child(label)
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    let composed = this.composed(cx);
                    this.emit(UiEvent::ComposerAction((action_id.clone(), composed)), cx)
                }))
        });
        let attachments = composer.attachments && !editing;
        let field_bounds = self.field_bounds.clone();
        Some(
            div()
                .on_children_prepainted(move |children, _, _| {
                    field_bounds.set(children.first().copied())
                })
                .w_full()
                .flex()
                .justify_center()
                .px(px(COLUMN_PADDING))
                .pb(px(12.))
                .pt(px(6.))
                .child(
                    div()
                        .id("fg-composer")
                        .key_context(FIELD_CONTEXT)
                        .w_full()
                        .max_w(px(COLUMN_WIDTH))
                        .flex()
                        .flex_col()
                        .gap(px(8.))
                        .px(px(10.))
                        .py(px(8.))
                        .rounded(px(11.))
                        .bg(ui.input_background)
                        .border_1()
                        .border_color(if focused {
                            ui.focus_border
                        } else {
                            ui.input_border
                        })
                        .on_action(cx.listener(Self::send))
                        // Esc closes the field's panel first, then leaves an edit.
                        .capture_action(cx.listener(panel::field_escape))
                        .on_action(cx.listener(Self::cancel_edit))
                        .on_action(
                            cx.listener(|this, _: &FormatBold, _, cx| this.format(Mark::Bold, cx)),
                        )
                        .on_action(cx.listener(|this, _: &FormatItalic, _, cx| {
                            this.format(Mark::Italic, cx)
                        }))
                        .on_action(cx.listener(|this, _: &FormatStrikethrough, _, cx| {
                            this.format(Mark::Strikethrough, cx)
                        }))
                        .on_action(cx.listener(|this, _: &FormatSpoiler, _, cx| {
                            this.format(Mark::Spoiler, cx)
                        }))
                        .on_action(cx.listener(|this, _: &FormatMonospace, _, cx| {
                            this.format(Mark::Monospace, cx)
                        }))
                        .on_action(cx.listener(Self::format_link))
                        .on_action(cx.listener(Self::show_field_menu))
                        // The suggestions' list (part 5) while it shows.
                        .on_action(cx.listener(|this, _: &prompt_input::MenuNext, _, cx| {
                            this.move_suggestion(1, cx)
                        }))
                        .on_action(cx.listener(|this, _: &prompt_input::MenuPrevious, _, cx| {
                            this.move_suggestion(-1, cx)
                        }))
                        .on_action(
                            cx.listener(|this, _: &prompt_input::MenuAccept, window, cx| {
                                this.accept_suggestion(None, window, cx)
                            }),
                        )
                        .on_action(cx.listener(|this, _: &prompt_input::MenuDismiss, _, cx| {
                            this.dismiss_suggestions(cx)
                        }))
                        .on_mouse_down(
                            MouseButton::Right,
                            cx.listener(|this, event: &MouseDownEvent, window, cx| {
                                cx.stop_propagation();
                                this.open_field_menu(event.position, window, cx)
                            }),
                        )
                        .when(attachments, |field| {
                            field
                                .drag_over::<ExternalPaths>(move |style, _, _, _| {
                                    style.border_color(ui.focus_border).bg(ui.drop_target)
                                })
                                .on_drop(cx.listener(|this, paths: &ExternalPaths, _, cx| {
                                    this.attach(paths.paths().to_vec(), cx)
                                }))
                        })
                        .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                            window.focus(&this.input.focus_handle(cx))
                        }))
                        .children(bar)
                        .children(chips)
                        .child(
                            div()
                                .w_full()
                                .min_w_0()
                                .flex()
                                .items_end()
                                .gap(px(8.))
                                .when(attachments, |row| {
                                    row.child(
                                        ui::icon_button("fg-attach", IconName::Paperclip, ui)
                                            .tooltip(ui::tooltip(tr("Attach Files"), None))
                                            .on_click(cx.listener(
                                                |this, _: &ClickEvent, window, cx| {
                                                    this.choose_files(window, cx)
                                                },
                                            )),
                                    )
                                })
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .flex_1()
                                        .min_w_0()
                                        .py(px(4.))
                                        .child(self.input.clone()),
                                )
                                .children(actions)
                                .children(keyboard_button)
                                .children(panel_button)
                                .child({
                                    let send_bounds = self.send_bounds.clone();
                                    div()
                                        .on_children_prepainted(move |children, _, _| {
                                            send_bounds.set(children.first().copied())
                                        })
                                        .child(
                                    div()
                                        .id("fg-send")
                                        .flex_none()
                                        .size(px(28.))
                                        .rounded(px(8.))
                                        .bg(ui.accent)
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .cursor_pointer()
                                        // Editing: a check mark — Save.
                                        .child(icon(
                                            if editing {
                                                IconName::Check
                                            } else {
                                                IconName::ArrowUp
                                            },
                                            ui.on_accent,
                                        ))
                                        // Not over Send's own menu (part 5).
                                        .when(self.menu.is_none(), |button| {
                                            button.tooltip(ui::tooltip(
                                                if editing { tr("Save") } else { tr("Send") },
                                                None,
                                            ))
                                        })
                                        .on_click(cx.listener(
                                            |this, _: &ClickEvent, window, cx| {
                                                this.send(&Send, window, cx)
                                            },
                                        ))
                                        // The other ways to send (part 5), not the field's
                                        // menu.
                                        .on_mouse_down(
                                            MouseButton::Right,
                                            cx.listener(
                                                |this, event: &MouseDownEvent, window, cx| {
                                                    cx.stop_propagation();
                                                    this.open_send_menu(event.position, window, cx)
                                                },
                                            ),
                                        ),
                                        )
                                }),
                        ),
                )
                // The suggestions over the field (part 5).
                .children(self.render_suggestions(window, cx))
                // The panel over the feed (part 4): outside the field's keys — ↵ in its search
                // isn't Send.
                .children(self.render_panel(window, cx))
                .into_any_element(),
        )
    }
}

impl Render for Conversation {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ui = Theme::ui(cx);
        self.sight.borrow_mut().drawn.clear();
        self.frame += 1;
        selection::prune(
            &self.drawn,
            self.frame,
            self.selection.as_ref().map(|(_, selection)| selection),
        );
        let feed =
            if self.order.is_empty() {
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_color(ui.text_muted)
                    .child(self.spec.empty_text.clone().unwrap_or_default())
                    .into_any_element()
            } else {
                let sight = self.sight.clone();
                let weak: WeakEntity<Self> = cx.entity().downgrade();
                let loading = |history: History| history == History::Loading;
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .child(
                        list(
                            self.list.clone(),
                            cx.processor(|this, ix, window, cx| this.render_item(ix, window, cx)),
                        )
                        .size_full(),
                    )
                    .child(drag_listener(weak.clone()))
                    // After the feed is laid out (its messages recorded where they were drawn): what
                    // is on screen, and the ends in sight.
                    .on_children_prepainted(move |children, window, cx| {
                        {
                            let mut sight = sight.borrow_mut();
                            sight.viewport = children.first().copied();
                            sight.active = window_active(window);
                        }
                        weak.update(cx, |this, cx| this.observe_sight(cx)).ok();
                    })
                    .when(loading(self.older), |feed| {
                        feed.child(loading_pill(ui).absolute().top(px(8.)))
                    })
                    .when(loading(self.newer), |feed| {
                        feed.child(loading_pill(ui).absolute().bottom(px(8.)))
                    })
                    .when(!self.at_bottom, |feed| {
                        feed.child(
                            div()
                                .id("fg-to-bottom")
                                .absolute()
                                .right(px(16.))
                                .bottom(px(12.))
                                .size(px(34.))
                                .rounded_full()
                                .bg(ui.elevated)
                                .border_1()
                                .border_color(ui.elevated_border)
                                .shadow_md()
                                .flex()
                                .items_center()
                                .justify_center()
                                .cursor_pointer()
                                .child(icon(IconName::ArrowDown, ui.text_muted))
                                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                                    this.scroll_to_bottom(cx)
                                })),
                        )
                    })
                    .into_any_element()
            };
        // A quote or an edit the plugin put over the field: the field takes the keyboard — only in
        // the active window (the user may work in another one).
        if std::mem::take(&mut self.take_keyboard) && window_active(window) {
            window.focus(&self.input.focus_handle(cx));
        }
        // A button in place of the field (part 5): "Join", "Mute", or a line where the user can't
        // write; the selection's bar in place of any of them while selecting messages.
        let composer = match self.spec.field_button.clone() {
            _ if self.selecting.is_some() => Some(self.render_selection_bar(ui, cx)),
            Some(button) => Some(self.render_field_button(&button, ui, cx)),
            // Reading only: the plugin's line in its place ("You can't write in this chat").
            None => self
                .render_composer(window, cx)
                .or_else(|| self.render_field_note(ui)),
        };
        // What plays (part 4): the players of what was on screen in the last frame start, the
        // others go; the bar of what plays with sound under the window's header, over the feed.
        self.media.begin_frame(self.shown, window, cx);
        let playing = self.render_playing_bar(cx);
        // The pinned message's bar (part 5) over it.
        let pinned = self.render_pinned_bar(window, cx);
        div()
            .key_context(CONTEXT)
            .track_focus(&self.focus_handle)
            .size_full()
            .flex()
            .flex_col()
            .on_action(cx.listener(Self::choose_action))
            .on_action(cx.listener(Self::send_with))
            .on_action(cx.listener(Self::copy_text))
            .on_action(cx.listener(Self::copy_selection))
            .on_action(cx.listener(Self::clear_selection))
            .on_action(cx.listener(Self::select_message))
            .on_action(cx.listener(Self::select_all_messages))
            // A press elsewhere (one on a message's text starts a new selection) clears it.
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _: &MouseDownEvent, _, cx| {
                    if this.selection.take().is_some() {
                        cx.notify();
                    }
                }),
            )
            // Typing while the feed has the keyboard (after a selection) goes on in the field.
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                let keys = &event.keystroke;
                let Some(typed) = keys
                    .key_char
                    .clone()
                    .filter(|text| !text.is_empty() && !text.chars().any(char::is_control))
                else {
                    return;
                };
                if keys.modifiers.platform
                    || keys.modifiers.control
                    || keys.modifiers.function
                    || this.spec.composer.is_none()
                    || this.spec.field_button.is_some()
                    || this.selecting.is_some()
                    || !this.focus_handle.is_focused(window)
                {
                    return;
                }
                this.selection = None;
                window.focus(&this.input.focus_handle(cx));
                this.input.update(cx, |input, cx| input.insert(&typed, cx));
                cx.stop_propagation();
                cx.notify();
            }))
            .on_action(cx.listener(Self::open_part))
            .on_action(cx.listener(Self::reveal_part))
            .on_action(cx.listener(Self::save_part_as))
            .children(pinned)
            .children(playing)
            .child(feed)
            // A bot's keyboard (part 5) between the feed and the field; not while selecting.
            .children(
                self.selecting
                    .is_none()
                    .then(|| self.render_reply_keyboard(ui, cx))
                    .flatten(),
            )
            .children(composer)
            // The row of reactions over a message's ☺ (part 5).
            .children(self.render_reactions_row(window, cx))
            .child(ContextMenu::slot(
                "fg-message-menu",
                self.menu.as_ref().map(|open| (&open.menu, open.position)),
            ))
    }
}
