//! A plugin's conversation (API 0.5, FluxGram part 1): the `conversation` element of a tool
//! window — a message feed with a field, as a chat. Its messages come as changes by id
//! (`ui.update-conversation`): put (add or replace, kept sorted by `order`), remove, the state of
//! the history above and below, the "New messages" line, a reveal, the field's quote and text.
//! A new view of the window keeps them (by the element's id): [`Conversation`] is an entity of its
//! own, [`crate::plugins::view::PluginView`] holds one per element and passes its events on.
//!
//! The feed is a gpui `list` of messages of any height, aligned to the bottom: only what is on
//! screen (and a screen around it) is laid out and drawn. Each change is spliced into the list by
//! the message's place, so a page of history put above leaves what the user sees where it is, and
//! a message put below the last one keeps the feed at the bottom if it was there. Scrolling within
//! about a screen of an end asks for more (`load-older`, `load-newer`, once per state of the
//! history); the messages on screen go to the plugin as `visible(first, last)`, at most every
//! [`VISIBLE_EVERY`] while scrolling and once more when it settles — only while the user can see
//! them: the conversation in sight (its window shown, its tab the active one) in the active window.
//! They go again when the window becomes active or the conversation comes into sight, and when a
//! put changes what is on screen (a new message at the bottom): the plugin marks them read.
//!
//! A message: incoming on the left (in a group the author's colored name on the first of a run,
//! the avatar beside the last), outgoing on the right in the accent bubble; the time, "edited" and
//! the delivery marks at the bubble's foot; a reply's quote, "Forwarded from"; styled text with
//! links and spoilers, code blocks highlighted as the language's files are, quotes, pictures (an
//! album as a grid), stickers without a bubble, files, link previews, placeholders, notices in the
//! middle; reactions under it. Its menu holds the plugin's actions (also on a bar over the hovered
//! message) and Flux's own: Copy Text; Open, Show in Finder (Explorer), Save As… for a downloaded
//! picture or file. The field: ↵ sends, ⇧↵ starts a line; the quote being answered with ×; files
//! by the paperclip, by dropping, by pasting (a pasted picture is saved to a file first), a picture
//! file's chip with its thumbnail; a file handed to the conversation is a picture the plugin may
//! show (`plugins::images::grant`). Editing a message (`editing`): a bar over the field with the
//! original text, the field takes the text; ↵ sends `edited`, Esc or × `edit-cancelled`; ↑ in the
//! empty field asks for the last message to edit (`edit-last`). A quote or an edit the plugin puts
//! over the field gives it the keyboard, when the window is the active one.
//!
//! Part 4 (API 0.5): voice messages, videos and animated stickers are [`media`]'s — players by
//! `flux-media`, frames asked for only while something plays on screen; the field's panel of
//! emoji, stickers and GIFs is [`panel`]'s. Part 5: the bar of the chat's pinned message over the
//! feed is [`pinned`]'s; the field shows its Markdown as it is typed ([`markup`]); its
//! suggestions — members for "@", bots' commands for "/" — are [`suggest`]'s; a right click on
//! Send lists the field's other ways to send (`send-options`, as `composed-with`) in a menu above
//! it; a plugin's picker under "<conversation>/field" opens above the field. A channel's
//! post shows its views at the foot, a forum's message its topic over the text, an advertisement
//! its label in place of the time; the buttons under a message, the button in place of the field
//! ("Join", "Mute") and a bot's keyboard over the field (its ⌨ in the field) are [`keyboard`]'s.
//! Selecting messages — "Select" in a message's menu, the circles, the bar in place of the field
//! with the plugin's `selection-actions` and Copy — is [`selecting`]'s; the messages to forward
//! (`forwarding`) have their bar over the field, like a quote, and ↵ sends them with no text.
//! A poll — voting, its results, a quiz's explanation — is [`poll`]'s; the reactions the user may
//! put (a ☺ on the hover bar opens their row, a chip under a message toggles its own) are
//! [`reactions`]'s.
//!
//! Nothing here asks for frames by itself: an idle conversation draws nothing.

mod keyboard;
mod markup;
mod media;
mod panel;
mod pinned;
mod poll;
mod reactions;
mod selecting;
mod suggest;

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use std::{cell::RefCell, rc::Rc};

use flux_plugin::api::events::UiEvent;
use flux_plugin::api::ui::{
    AvatarSpec, Composed, ConversationChange, ConversationSpec, Delivery, FileSpec, History,
    ImageShape, ImageSpec, LinkPreview, Message, MessageEdit, MessagePart, MessageQuote,
    MessageTranscript, RichSpan, RowAction, TranscriptState, VideoKind,
};
use gpui::{
    Action, AnyElement, App, Bounds, ClickEvent, ClipboardItem, Context, DismissEvent,
    DispatchPhase, Entity, EventEmitter, ExternalPaths, FocusHandle, Focusable, FontStyle,
    FontWeight, Hsla, InteractiveText, KeyBinding, KeyDownEvent, ListAlignment, ListOffset,
    ListState, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, ObjectFit, Pixels, Point,
    Render, SharedString, StrikethroughStyle, StyledText, Subscription, Task, TextRun,
    UnderlineStyle, WeakEntity, Window, actions, canvas, div, font, img, list, prelude::*, px,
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
use crate::media::image_popup::{self, ImagePopup, MediaItem, VideoItem};
use crate::media::image_view::ImageSource;

actions!(
    plugin_conversation,
    [
        /// ↵ in the field: sends it (saves the edited message).
        Send,
        /// Esc in the field: leaves the editing of a message.
        CancelEdit,
        /// ⌘C: the selected part of a message's text.
        CopySelection,
        /// Esc: the selection goes (only then — otherwise Esc does what it did).
        ClearSelection,
        /// The field's formatting (API 0.5): the selection between Markdown marks.
        FormatBold,
        FormatItalic,
        FormatStrikethrough,
        FormatSpoiler,
        FormatMonospace,
        /// ⌘K: asks the address, then `[text](address)`.
        FormatLink,
        /// ⇧F10 in the field: its menu, from the keyboard.
        ShowFieldMenu,
        /// ⌘A while selecting messages (part 5): every loaded one.
        SelectAllMessages,
    ]
);

/// "Select" in a message's menu (part 5): selecting messages starts with it.
#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = plugin_conversation, no_json)]
struct SelectMessage {
    message: String,
}

/// A plugin's action of a message, from its menu: with the selected part of the message's text
/// and where it starts, when the menu opened over a selection in it.
#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = plugin_conversation, no_json)]
struct ChooseAction {
    message: String,
    action: String,
    quote: Option<(String, u32)>,
}

/// One of the field's other ways to send (API 0.5, part 5), from the Send button's menu.
#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = plugin_conversation, no_json)]
struct SendWith {
    option: String,
}

/// Copy Text of a message's menu: the selected part of its text, when the menu opened over one.
#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = plugin_conversation, no_json)]
struct CopyText {
    message: String,
    selected: Option<String>,
}

/// Open, Show in Finder, Save As… of a downloaded picture or file (by the part's index).
#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = plugin_conversation, no_json)]
struct OpenPart {
    message: String,
    part: usize,
}

#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = plugin_conversation, no_json)]
struct RevealPart {
    message: String,
    part: usize,
}

#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = plugin_conversation, no_json)]
struct SavePartAs {
    message: String,
    part: usize,
}

const CONTEXT: &str = "PluginConversation";
const FIELD_CONTEXT: &str = "PluginConversationField";

pub fn init(cx: &mut App) {
    let field = Some(FIELD_CONTEXT);
    crate::base::keymap::bind_keys(
        cx,
        [
            KeyBinding::new("enter", Send, field),
            KeyBinding::new("escape", CancelEdit, field),
            KeyBinding::new("cmd-c", CopySelection, Some(CONTEXT)),
            KeyBinding::new("escape", ClearSelection, Some(CONTEXT)),
            KeyBinding::new("cmd-a", SelectAllMessages, Some(CONTEXT)),
            // The field's formatting: in the field they win over the window's keys (⌘K Commit,
            // ⇧⌘P the palette); without formatting the action passes them on.
            KeyBinding::new("cmd-b", FormatBold, field),
            KeyBinding::new("cmd-i", FormatItalic, field),
            KeyBinding::new("cmd-shift-x", FormatStrikethrough, field),
            KeyBinding::new("cmd-shift-p", FormatSpoiler, field),
            KeyBinding::new("cmd-shift-m", FormatMonospace, field),
            KeyBinding::new("cmd-k", FormatLink, field),
            KeyBinding::new("shift-f10", ShowFieldMenu, field),
        ],
    );
}

/// The feed's column: centered, no wider than this.
const COLUMN_WIDTH: f32 = 760.;
const COLUMN_PADDING: f32 = 12.;
/// A bubble is no wider than this, and than [`BUBBLE_SHARE`] of the column.
const BUBBLE_WIDTH: f32 = 600.;
const BUBBLE_SHARE: f32 = 0.86;
const BUBBLE_RADIUS: f32 = 12.;
/// The corner of a bubble toward its author's side, on the last of a run.
const TAIL_RADIUS: f32 = 4.;
const BUBBLE_PADDING_X: f32 = 12.;
const BUBBLE_PADDING_Y: f32 = 7.;
const AVATAR_SIZE: f32 = 34.;
const AVATAR_GAP: f32 = 10.;
/// Between messages of different authors, and within a run.
const MESSAGE_GAP: f32 = 10.;
const RUN_GAP: f32 = 3.;
const PHOTO_WIDTH: f32 = 360.;
const PHOTO_HEIGHT: f32 = 360.;
const ALBUM_GAP: f32 = 3.;
const STICKER_SIZE: f32 = 160.;
const PICTURE_RADIUS: f32 = 8.;
const FILE_ICON: f32 = 38.;
/// The thumbnail of a picture file's chip in the field.
const CHIP_THUMBNAIL: f32 = 18.;
/// The files the field shows as pictures: a chip with a thumbnail.
const PICTURE_EXTENSIONS: [&str; 5] = ["png", "jpg", "jpeg", "webp", "gif"];
/// Two tall screens are laid out above and below what is seen so fast scrolling past photos and
/// videos never hits unmeasured zero-height items.
const OVERDRAW: f32 = 2000.;
/// Ask for older / newer history this many items before the edge becomes visible.
const LOAD_AHEAD: usize = 8;
/// `visible` goes out at most this often while scrolling.
const VISIBLE_EVERY: Duration = Duration::from_millis(200);
/// `draft-changed` goes out this long after the typing stops.
const DRAFT_DELAY: Duration = Duration::from_millis(300);
/// The viewer's blurred preview of a picture not downloaded yet is at most this large across.
const PREVIEW_SIDE: f32 = 1280.;
/// A revealed message stays marked this long.
const REVEAL_MARK: Duration = Duration::from_millis(1400);
const TEXT_SIZE: f32 = 13.;
const LINE_HEIGHT: f32 = 19.;

/// What the conversation tells its window: an event for the plugin.
pub enum ConversationEvent {
    Ui(UiEvent),
}

/// The open menu of a message.
struct Menu {
    menu: Entity<ContextMenu>,
    position: Point<Pixels>,
    /// Where the keyboard goes back when the menu closes with it (Esc): the feed, or the field.
    return_focus: FocusHandle,
    _subscriptions: [Subscription; 2],
}

/// Which messages were on screen in the last frame (indices in the feed), as drawn.
#[derive(Default)]
struct Sight {
    /// The feed's area.
    viewport: Option<Bounds<Pixels>>,
    /// Each drawn message's index and bounds (with the screen around what is seen).
    drawn: Vec<(usize, Bounds<Pixels>)>,
    /// The frame was drawn in the active window: the user may be looking.
    active: bool,
}

/// The picture viewer opened on a picture whose full size isn't there yet (API 0.5): the message
/// put again with it swaps the viewer to it.
struct Viewer {
    popup: WeakEntity<ImagePopup>,
    message: String,
    part: usize,
    /// The picture's place among the viewer's pictures.
    index: usize,
    /// The viewer shows the picture's `path` (not its preview).
    shows_path: bool,
}

/// A code block of a message, highlighted in the background.
struct Code {
    text: String,
    blocks: Vec<Block>,
    _highlight: Task<()>,
}

/// Local transcript overlay kept per message id (API 0.10).
#[derive(Clone, Debug, PartialEq, Eq)]
struct TranscriptOverlay {
    state: TranscriptState,
    text: Option<String>,
    action: String,
    collapsed: bool,
}

impl TranscriptOverlay {
    /// Whether this overlay adds an expanded transcript block below the voice/video control.
    fn expands_layout(&self) -> bool {
        self.state == TranscriptState::Ready && !self.collapsed
    }
}

pub struct Conversation {
    plugin: SharedString,
    spec: ConversationSpec,
    /// The title of the view's header (a chat's name): who a one-to-one chat's messages without
    /// an author are from.
    title: Option<SharedString>,
    /// The messages by id.
    messages: HashMap<String, Message>,
    /// The ids in the feed's order (by `order`, then by id).
    order: Vec<String>,
    list: ListState,
    older: History,
    newer: History,
    /// `load-older` (`load-newer`) went out in this state of the history.
    asked_older: bool,
    asked_newer: bool,
    unread_from: Option<String>,
    /// The feed had messages: the first fill opened at `unread-from`.
    filled: bool,
    /// The quote over the field.
    reply_to: Option<MessageQuote>,
    /// The message the field edits (`editing`): its bar over the field, ↵ saves it.
    editing: Option<MessageEdit>,
    /// A quote or an edit came over the field: the next frame gives it the keyboard (when the
    /// window is the active one).
    take_keyboard: bool,
    input: Entity<PromptInput>,
    attachments: Vec<PathBuf>,
    /// The text the plugin put in the field last (`draft`): not echoed as `draft-changed`.
    plugin_draft: Option<String>,
    draft_timer: Option<Task<()>>,
    sight: Rc<RefCell<Sight>>,
    /// The last `visible` sent, when, and the one waiting for its turn. None while the user can't
    /// see the conversation: the range goes again when they can.
    visible_sent: Option<(String, String)>,
    /// In sight: the window shown, the tab the active one ([`Conversation::set_shown`]).
    shown: bool,
    visible_at: Option<Instant>,
    visible_timer: Option<Task<()>>,
    /// The newest message is on screen: no jump-to-bottom button.
    at_bottom: bool,
    revealed: Option<(String, Instant)>,
    /// Spoilers the user opened: (message, part).
    open_spoilers: HashSet<(String, usize)>,
    code: HashMap<(String, usize), Code>,
    /// The selected part of a message's text: the message, and the selection in the texts it
    /// draws ([`selection`], by the message's [`select_key`]).
    selection: Option<(String, Selection)>,
    /// The texts of the messages drawn lately and where they were laid out: the mouse finds its
    /// place in them.
    drawn: selection::Drawn,
    /// Frames drawn: the texts of a frame replace those of the frame before.
    frame: u64,
    viewer: Option<Viewer>,
    /// Where the field was drawn last: its menu from the keyboard opens there.
    field_bounds: Rc<std::cell::Cell<Option<Bounds<Pixels>>>>,
    menu: Option<Menu>,
    /// The players of the voice messages, videos and animated stickers (part 4).
    media: media::Media,
    /// The field's panel of emoji, stickers and GIFs (part 4).
    panel: panel::Panel,
    /// The bar of the pinned message over the feed (part 5).
    pinned: Option<flux_plugin::api::ui::PinnedSpec>,
    /// The field's suggestions for "@" and "/" (part 5).
    suggest: suggest::Suggest,
    /// A bot's keyboard over the field (part 5), and whether it shows (the field's ⌨).
    reply_keyboard: Option<flux_plugin::api::ui::ReplyKeyboard>,
    keyboard_open: bool,
    /// The messages selected while selecting them (part 5): the selection's bar in place of the
    /// field.
    selecting: Option<selecting::Selecting>,
    /// The messages to forward (part 5): their bar over the field, ↵ sends even with no text.
    forwarding: Option<MessageQuote>,
    /// What the user checked in the polls and the quizzes' explanations opened (part 5).
    polls: poll::Polls,
    /// The row of reactions open over a message's ☺ (part 5).
    reacting: Option<reactions::Reacting>,
    /// Where Send was drawn last: its menu opens above it (part 5).
    send_bounds: Rc<std::cell::Cell<Option<Bounds<Pixels>>>>,
    /// Transcript overlays for voice and round-video messages by message id (API 0.10).
    transcripts: HashMap<String, TranscriptOverlay>,
    /// Last column width used to lay out items: a change from the first-frame default remeasures.
    last_column: f32,
    focus_handle: FocusHandle,
    _subscriptions: Vec<Subscription>,
}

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

    fn emit(&self, event: UiEvent, cx: &mut Context<Self>) {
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
    fn position(&self, id: &str) -> Option<usize> {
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
    fn remeasure_all(&self) {
        self.list.invalidate(0..self.list.item_count());
    }

    /// Lays a message out again on the next frame while keeping its cached height in the list
    /// until then so scrolling never skips past it or jumps.
    fn remeasure(&self, ix: usize) {
        self.list.invalidate(ix..ix + 1);
    }

    /// Scrolls to a message and marks it for a moment.
    fn reveal(&mut self, id: &str) {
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
    fn click_picture(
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
    fn allowed_path(&self, path: Option<&String>, cx: &mut App) -> Option<PathBuf> {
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

    fn open_menu(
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
    fn drag_selection(&mut self, position: Point<Pixels>, cx: &mut Context<Self>) {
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
    fn end_selection(&mut self, cx: &mut Context<Self>) {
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

/// How a message is drawn in its place.
struct Look {
    ui: UiColors,
    /// The column's width.
    column: f32,
    first_of_run: bool,
    last_of_run: bool,
    /// Revealed: how far its mark has faded (0–1).
    marked: Option<f32>,
}

/// The width a bubble's content needs, up to `inner`: its widest text line as shaped, its
/// pictures, files and the like; code and link previews take the whole width.
fn natural_width(message: &Message, inner: f32, ui: UiColors, window: &mut Window) -> f32 {
    let regular = |text: &str, size: f32, window: &mut Window| {
        text.lines()
            .map(|line| shaped_width(line, font(theme::UI_FONT), size, window))
            .fold(0., f32::max)
    };
    let mut width: f32 = 64.;
    if let Some(author) = message
        .author
        .as_ref()
        .filter(|author| author.avatar.is_some() || message.sponsored.is_some())
    {
        let mut name = font(theme::UI_FONT);
        name.weight = FontWeight::SEMIBOLD;
        width = width.max(shaped_width(&author.name, name, theme::TEXT_SM, window));
    }
    if let Some(forwarded) = &message.forwarded {
        width = width.max(regular(
            &trf("Forwarded from {0}", &[forwarded]),
            theme::TEXT_SM,
            window,
        ));
    }
    if message.reply.is_some() {
        width = width.max(180.);
    }
    // The time, "edited" and the mark; a post's views; an advertisement's label.
    let mut foot: f32 = if message.edited { 100. } else { 56. };
    if let Some(views) = message.views {
        foot += 18. + regular(&short_count(views), 10.5, window);
        if let Some(author) = message
            .author
            .as_ref()
            .filter(|author| author.avatar.is_none())
        {
            foot += 8. + regular(&author.name, 10.5, window).min(180.);
        }
    }
    if let Some(label) = &message.sponsored {
        foot = 8. + regular(label, 10.5, window);
    }
    width = width.max(foot);
    if let Some(topic) = &message.topic {
        let mut medium = font(theme::UI_FONT);
        medium.weight = FontWeight::MEDIUM;
        width = width.max(shaped_width(&topic.title, medium, theme::TEXT_SM, window) + 12.);
    }
    if !message.keyboard.is_empty() {
        let mut medium = font(theme::UI_FONT);
        medium.weight = FontWeight::MEDIUM;
        let texts: Vec<Vec<f32>> = message
            .keyboard
            .iter()
            .map(|row| {
                row.iter()
                    .map(|button| {
                        shaped_width(&button.text, medium.clone(), theme::TEXT_SM, window)
                    })
                    .collect()
            })
            .collect();
        // The keyboard is as wide as the bubble: its width less the bubble's padding.
        width = width.max(keyboard::needed_width(&texts) - 2. * BUBBLE_PADDING_X - 2.);
    }
    width = width.max(message.reactions.len() as f32 * 52.);
    let mut pictures = 0;
    for part in &message.parts {
        let part_width = match part {
            MessagePart::Text(spans) | MessagePart::Notice(spans) => rich_width(spans, ui, window),
            MessagePart::Quote(spans) => rich_width(spans, ui, window) + 10.,
            MessagePart::Code(_) | MessagePart::Link(_) => inner,
            MessagePart::Image(spec) | MessagePart::Sticker(spec) => {
                pictures += 1;
                if pictures > 1 {
                    inner.min(PHOTO_WIDTH)
                } else {
                    fit(
                        spec.width,
                        spec.height,
                        inner.min(PHOTO_WIDTH),
                        PHOTO_HEIGHT,
                    )
                    .0
                }
            }
            // The name is drawn in the medium weight.
            MessagePart::File(file) => {
                let mut medium = font(theme::UI_FONT);
                medium.weight = FontWeight::MEDIUM;
                FILE_ICON + 11. + shaped_width(&file.name, medium, TEXT_SIZE, window).max(140.)
            }
            MessagePart::Placeholder(placeholder) => {
                22. + regular(&placeholder.text, TEXT_SIZE, window)
            }
            // ▶, a waveform worth looking at, the length.
            MessagePart::Voice(_) => inner.min(280.),
            MessagePart::Poll(_) => inner.min(poll::WIDTH),
            MessagePart::Video(spec) => match spec.kind {
                VideoKind::Round => media::ROUND_SIDE,
                VideoKind::Video | VideoKind::Gif => {
                    fit(
                        spec.poster.width,
                        spec.poster.height,
                        inner.min(PHOTO_WIDTH),
                        PHOTO_HEIGHT,
                    )
                    .0
                }
            },
        };
        width = width.max(part_width);
    }
    width.ceil().min(inner)
}

/// The width of rich spans as one line each (a line break starts another).
fn rich_width(spans: &[RichSpan], ui: UiColors, window: &mut Window) -> f32 {
    let (text, runs, ..) = rich_runs(spans, true, ui);
    if text.is_empty() {
        return 0.;
    }
    if !text.contains('\n') {
        return f32::from(
            window
                .text_system()
                .shape_line(text.into(), px(TEXT_SIZE), &runs, None)
                .width,
        ) + 1.;
    }
    // Lines in the regular font, with a little room for bold and code.
    text.lines()
        .map(|line| shaped_width(line, font(theme::UI_FONT), TEXT_SIZE, window) * 1.06)
        .fold(0., f32::max)
}

fn shaped_width(text: &str, run_font: gpui::Font, size: f32, window: &mut Window) -> f32 {
    if text.is_empty() {
        return 0.;
    }
    let run = TextRun {
        len: text.len(),
        font: run_font,
        color: gpui::black(),
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    f32::from(
        window
            .text_system()
            .shape_line(text.to_string().into(), px(size), &[run], None)
            .width,
    ) + 1.
}

/// Messages of one run: the same side and author, no notice between.
fn same_run(a: &Message, b: &Message) -> bool {
    let notice = |message: &Message| matches!(message.parts.first(), Some(MessagePart::Notice(_)));
    a.outgoing == b.outgoing
        && !notice(a)
        && !notice(b)
        && a.author.as_ref().map(|author| &author.name)
            == b.author.as_ref().map(|author| &author.name)
}

/// True when `old` and `new` produce the exact same laid-out box dimensions (so updating the
/// message in place — e.g. as photos, thumbnails, full sizes, videos, avatars, progress or
/// delivery marks arrive — does not need to re-measure the list item).
fn layout_same(old: &Message, new: &Message) -> bool {
    old.outgoing == new.outgoing
        && old.date == new.date
        && old.edited == new.edited
        && old.delivery.is_some() == new.delivery.is_some()
        && author_layout_same(old.author.as_ref(), new.author.as_ref())
        && old.forwarded == new.forwarded
        && old.reply == new.reply
        && old.reactions == new.reactions
        && old.views == new.views
        && old.topic == new.topic
        && old.sponsored == new.sponsored
        && old.keyboard == new.keyboard
        && old.parts.len() == new.parts.len()
        && old
            .parts
            .iter()
            .zip(&new.parts)
            .all(|(a, b)| part_layout_same(a, b))
}

fn author_layout_same(
    a: Option<&flux_plugin::api::ui::MessageAuthor>,
    b: Option<&flux_plugin::api::ui::MessageAuthor>,
) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(a), Some(b)) => a.name == b.name && a.avatar.is_some() == b.avatar.is_some(),
        _ => false,
    }
}

fn image_layout_same(a: &ImageSpec, b: &ImageSpec) -> bool {
    a.width == b.width && a.height == b.height && a.shape == b.shape
}

fn part_layout_same(a: &MessagePart, b: &MessagePart) -> bool {
    match (a, b) {
        (MessagePart::Image(a), MessagePart::Image(b))
        | (MessagePart::Sticker(a), MessagePart::Sticker(b)) => image_layout_same(a, b),
        (MessagePart::Video(a), MessagePart::Video(b)) => {
            a.kind == b.kind
                && a.poster.width == b.poster.width
                && a.poster.height == b.poster.height
        }
        (MessagePart::Voice(_), MessagePart::Voice(_)) => true,
        (MessagePart::File(a), MessagePart::File(b)) => {
            a.name == b.name && a.size == b.size && a.progress.is_some() == b.progress.is_some()
        }
        (MessagePart::Link(a), MessagePart::Link(b)) => {
            a.url == b.url
                && a.site == b.site
                && a.title == b.title
                && a.description == b.description
                && match (&a.image, &b.image) {
                    (None, None) => true,
                    (Some(a), Some(b)) => image_layout_same(a, b),
                    _ => false,
                }
        }
        _ => a == b,
    }
}

fn code_parts_changed(old: &Message, new: &Message) -> bool {
    fn codes(message: &Message) -> impl Iterator<Item = (usize, &flux_plugin::api::ui::CodeBlock)> {
        message
            .parts
            .iter()
            .enumerate()
            .filter_map(|(i, part)| match part {
                MessagePart::Code(code) => Some((i, code)),
                _ => None,
            })
    }
    codes(old).ne(codes(new))
}

/// A picture of `width` × `height` within `max_width` × `max_height`, never larger than itself;
/// an unknown size takes a box of 4:3.
fn fit(width: u32, height: u32, max_width: f32, max_height: f32) -> (f32, f32) {
    if width == 0 || height == 0 {
        let width = max_width.min(240.);
        return (width, (width * 0.75).min(max_height));
    }
    let (width, height) = (width as f32, height as f32);
    let scale = (max_width / width).min(max_height / height).min(1.);
    (
        (width * scale).round().max(1.),
        (height * scale).round().max(1.),
    )
}

/// A picture at `size` (logical pixels): its file decoded at that size, the blurred preview until
/// then, or a dim box; the download's progress over it; a video's ▶ in the middle and its label
/// (the length, "GIF") in a pill at the top-left corner — at the bottom's middle of a round one,
/// whose box is a square. Shared with the window's `image` element and the gallery.
pub fn render_picture(
    spec: &ImageSpec,
    size: (f32, f32),
    plugin: &str,
    view: gpui::EntityId,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let ui = Theme::ui(cx);
    let scale = window.scale_factor();
    let round = spec.shape == ImageShape::Circle;
    let size = match round {
        true => (size.0.min(size.1), size.0.min(size.1)),
        false => size,
    };
    let radius = match spec.shape {
        ImageShape::Rounded => px(PICTURE_RADIUS),
        ImageShape::Square => px(0.),
        ImageShape::Circle => px(size.0 / 2.),
    };
    let device = |side: f32| (side * scale).ceil() as u32;
    let file = spec
        .path
        .as_ref()
        .map(PathBuf::from)
        .filter(|path| crate::plugins::images::allowed(plugin, path, cx))
        .and_then(|path| {
            crate::plugins::images::file(&path, device(size.0), device(size.1), view, cx)
        });
    let shown = file.or_else(|| {
        spec.preview
            .as_ref()
            .and_then(|bytes| crate::plugins::images::preview(bytes, size.0, size.1, view, cx))
    });
    // Over the picture, white on a dark glass in both themes, as a player's controls.
    let shade = |alpha: f32| gpui::black().opacity(alpha);
    let label = spec.label.as_deref().map(|label| {
        let pill = div()
            .absolute()
            .h(px(18.))
            .px(px(6.))
            .flex()
            .items_center()
            .rounded_full()
            .bg(shade(0.55))
            .text_size(px(theme::TEXT_XS))
            .font_weight(FontWeight::MEDIUM)
            .text_color(gpui::white())
            .whitespace_nowrap()
            .child(label.replace('\n', " "));
        match round {
            true => div()
                .absolute()
                .left_0()
                .right_0()
                .bottom(px((size.1 * 0.08).max(6.)))
                .flex()
                .justify_center()
                .child(pill.relative()),
            false => pill.top(px(6.)).left(px(6.)),
        }
    });
    let play = (spec.play && spec.progress.is_none()).then(|| {
        let side = (size.0.min(size.1) * 0.28).clamp(26., 48.);
        div()
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .child(
                div()
                    .size(px(side))
                    .rounded_full()
                    .bg(shade(0.45))
                    .flex()
                    .items_center()
                    .justify_center()
                    // The triangle's weight sits left of its box: a nudge centers it by eye.
                    .child(
                        icon(IconName::Play, gpui::white())
                            .size(px((side * 0.42).round()))
                            .ml(px(side * 0.05)),
                    ),
            )
    });
    div()
        .relative()
        .flex_none()
        .w(px(size.0))
        .h(px(size.1))
        .rounded(radius)
        .overflow_hidden()
        .bg(UiColors::tint(ui.foreground, 0.06))
        .children(shown.map(|image| {
            img(image)
                .size_full()
                .rounded(radius)
                .object_fit(ObjectFit::Cover)
        }))
        .children(play)
        .children(spec.progress.map(|done| {
            div()
                .absolute()
                .inset_0()
                .flex()
                .items_center()
                .justify_center()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(4.))
                        .px(px(8.))
                        .h(px(24.))
                        .rounded_full()
                        .bg(gpui::rgba(0x000000a0))
                        .text_size(px(theme::TEXT_XS))
                        .text_color(gpui::white())
                        .child(icon(IconName::Download, gpui::white()).size(px(12.)))
                        .child(format!("{}%", (done.clamp(0., 1.) * 100.).round() as u32)),
                )
        }))
        .children(label)
        .into_any_element()
}

/// An avatar `size` across: the picture, or the initials on the avatar color.
pub fn render_avatar(
    spec: &AvatarSpec,
    size: f32,
    plugin: &str,
    view: gpui::EntityId,
    window: &mut Window,
    cx: &mut App,
) -> gpui::Div {
    let scale = window.scale_factor();
    let device = (size * scale).ceil() as u32;
    let picture = spec
        .image
        .as_ref()
        .map(PathBuf::from)
        .filter(|path| crate::plugins::images::allowed(plugin, path, cx))
        .and_then(|path| crate::plugins::images::file(&path, device, device, view, cx));
    let initials: String = spec.initials.chars().take(2).collect();
    div()
        .flex_none()
        .size(px(size))
        .rounded_full()
        .overflow_hidden()
        .bg(theme::avatar_color(spec.color))
        .flex()
        .items_center()
        .justify_center()
        .text_color(gpui::white())
        .text_size(px((size * 0.4).round()))
        .font_weight(FontWeight::SEMIBOLD)
        .map(|avatar| match picture {
            // A pixel radius: gpui clips a picture by its own corners, not by its parent's.
            Some(image) => avatar.child(
                img(image)
                    .size_full()
                    .rounded(px(size / 2.))
                    .object_fit(ObjectFit::Cover),
            ),
            None => avatar.child(initials),
        })
}

/// A quote: the author in their color, one line of the text, a bar on the left.
fn quote_block(quote: &MessageQuote, color: Hsla, ui: UiColors) -> gpui::Div {
    quote_lines(quote.author.clone().into(), &quote.text, color, ui)
}

/// A title in `color` over one line of text, a bar on the left: a quote, the message being
/// edited.
fn quote_lines(title: SharedString, text: &str, color: Hsla, ui: UiColors) -> gpui::Div {
    div()
        .min_w_0()
        .flex()
        .flex_col()
        .px(px(8.))
        .pt(px(3.))
        .pb(px(4.))
        .rounded(px(ui::RADIUS_XS))
        .border_l_2()
        .border_color(color)
        .bg(UiColors::tint(color, 0.08))
        .text_size(px(theme::TEXT_SM))
        .child(
            div()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(color)
                .truncate()
                // Reserve the title line's height even while a reply target is still being fetched.
                .child(if title.is_empty() {
                    SharedString::from("\u{00A0}")
                } else {
                    title
                }),
        )
        .child(
            div()
                .text_color(ui.text_muted)
                .truncate()
                .child(text.replace('\n', " ")),
        )
}

/// The bar over the field: an icon, what it is about (a quote, the message being edited), ×.
fn field_bar(
    glyph: IconName,
    block: gpui::Div,
    close: gpui::Stateful<gpui::Div>,
    ui: UiColors,
) -> gpui::Div {
    div()
        .flex()
        .items_center()
        .gap(px(9.))
        .px(px(4.))
        .pb(px(6.))
        .border_b_1()
        .border_color(ui.divider)
        .child(icon(glyph, ui.accent_text))
        .child(block.flex_1().min_w_0())
        .child(close)
}

/// A file the field shows as a picture (its chip has a thumbnail): PNG, JPEG, WebP, GIF.
/// The field's styling: its Markdown as it is typed when the field has formatting (part 5).
fn styling(spec: &ConversationSpec) -> Option<prompt_input::Styling> {
    spec.composer
        .as_ref()
        .is_some_and(|composer| composer.formatting)
        .then_some(markup::markup as prompt_input::Styling)
}

fn is_picture(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| {
            PICTURE_EXTENSIONS
                .iter()
                .any(|picture| extension.eq_ignore_ascii_case(picture))
        })
}

/// The window is the one the user works in (a scenario in the background counts as such).
fn window_active(window: &Window) -> bool {
    #[cfg(feature = "scenario")]
    if crate::app::scenario::background() {
        return true;
    }
    window.is_window_active()
}

fn render_notice(spans: &[RichSpan], ui: UiColors) -> AnyElement {
    let text: String = spans.iter().map(|span| span.text.as_str()).collect();
    div()
        .w_full()
        .flex()
        .justify_center()
        .child(
            div()
                .px(px(10.))
                .py(px(2.))
                .rounded(px(10.))
                .bg(UiColors::tint(ui.foreground, 0.05))
                .text_size(px(theme::TEXT_SM))
                .text_color(ui.text_muted)
                .child(text),
        )
        .into_any_element()
}

/// The time, "edited" and the delivery mark at a bubble's foot (under a sticker, on a pill).
fn render_meta(message: &Message, under_sticker: bool, ui: UiColors) -> AnyElement {
    let minutes = local_seconds(message.date).rem_euclid(86_400) / 60;
    let clock = format!("{:02}:{:02}", minutes / 60, minutes % 60);
    let mark = message.delivery.map(|delivery| match delivery {
        Delivery::Sending => icon(IconName::Clock, ui.dim),
        Delivery::Sent => icon(IconName::Check, ui.dim),
        Delivery::Read => icon(IconName::CheckAll, ui.accent_text),
        Delivery::Failed => icon(IconName::Error, ui.error),
    });
    let meta = div()
        .flex()
        .items_center()
        .gap(px(4.))
        .text_size(px(10.5))
        .text_color(ui.dim)
        .when(under_sticker, |meta| {
            meta.px(px(6.))
                .py(px(1.))
                .rounded(px(8.))
                .bg(UiColors::tint(ui.shadow, 0.35))
                .text_color(ui.text_muted)
        });
    // A channel's post signed by its author (part 5): the name, dim, before the views.
    let signature = message
        .views
        .and(message.author.as_ref())
        .filter(|author| author.avatar.is_none())
        .map(|author| author.name.clone());
    // An advertisement (part 5): its label in place of the time and the marks.
    let meta = match &message.sponsored {
        Some(label) => meta.child(label.clone()),
        None => meta
            .children(signature.map(|name| div().max_w(px(180.)).mr(px(4.)).truncate().child(name)))
            // A channel's post (part 5): the eye and how many have seen it.
            .when_some(message.views, |meta, views| {
                meta.child(icon(IconName::Eye, ui.dim).size(px(12.)))
                    .child(div().mr(px(4.)).child(short_count(views)))
            })
            .when(message.edited, |meta| meta.child(tr("edited")))
            .child(clock)
            .children(mark.map(|mark| mark.size(px(12.)))),
    };
    // At the bubble's right; under an incoming sticker, at its left.
    div()
        .flex()
        .map(|row| {
            if under_sticker && !message.outgoing {
                row.justify_start()
            } else {
                row.justify_end()
            }
        })
        .child(meta)
        .into_any_element()
}

/// A post's views as Telegram's apps write them: "950", "1.2K", "12K", "1.5M".
fn short_count(count: u32) -> String {
    let short = |value: f64, unit: &str| {
        let text = if value < 10. {
            format!("{:.1}", (value * 10.).floor() / 10.)
        } else {
            format!("{}", value.floor())
        };
        format!("{}{unit}", text.trim_end_matches(".0"))
    };
    match count {
        0..1_000 => count.to_string(),
        1_000..1_000_000 => short(f64::from(count) / 1e3, "K"),
        _ => short(f64::from(count) / 1e6, "M"),
    }
}

/// A day's line between days: "Today", "Yesterday", "17 November", with the year when not this
/// one.
fn day_divider(local: i64, now: i64, ui: UiColors) -> AnyElement {
    let (day, today) = (local.div_euclid(86_400), now.div_euclid(86_400));
    let label = if day == today {
        tr("Today").to_string()
    } else if day + 1 == today {
        tr("Yesterday").to_string()
    } else {
        let (year, month, date) = civil_date(day);
        let (this_year, _, _) = civil_date(today);
        let month = month_day(month, date);
        if year == this_year {
            month
        } else {
            format!("{month} {year}")
        }
    };
    div()
        .w_full()
        .flex()
        .justify_center()
        .pb(px(6.))
        .child(
            div()
                .px(px(10.))
                .py(px(2.))
                .rounded(px(10.))
                .bg(UiColors::tint(ui.foreground, 0.047))
                .text_size(px(11.5))
                .text_color(ui.text_muted)
                .child(label),
        )
        .into_any_element()
}

/// The "New messages" line.
fn unread_divider(column: f32, ui: UiColors) -> AnyElement {
    let line = || div().flex_1().h(px(1.)).bg(UiColors::tint(ui.accent, 0.33));
    div()
        .w(px(column))
        .flex()
        .items_center()
        .gap(px(10.))
        .py(px(4.))
        .text_size(px(11.5))
        .text_color(ui.accent_text)
        .child(line())
        .child(tr("New messages"))
        .child(line())
        .into_any_element()
}

fn loading_pill(ui: UiColors) -> gpui::Div {
    div().left_0().right_0().flex().justify_center().child(
        div()
            .px(px(10.))
            .py(px(2.))
            .rounded(px(10.))
            .bg(ui.elevated)
            .border_1()
            .border_color(ui.elevated_border)
            .text_size(px(theme::TEXT_SM))
            .text_color(ui.text_muted)
            .child(tr("Loading…")),
    )
}

/// "17 November".
fn month_day(month: u32, day: u32) -> String {
    let template = match month {
        1 => "January {0}",
        2 => "February {0}",
        3 => "March {0}",
        4 => "April {0}",
        5 => "May {0}",
        6 => "June {0}",
        7 => "July {0}",
        8 => "August {0}",
        9 => "September {0}",
        10 => "October {0}",
        11 => "November {0}",
        _ => "December {0}",
    };
    trf(template, &[&day])
}

/// `http`, `https` and `mailto`: the links Flux opens in the browser by itself.
fn is_web_link(link: &str) -> bool {
    ["http://", "https://", "mailto:"].iter().any(|scheme| {
        link.get(..scheme.len())
            .is_some_and(|start| start.eq_ignore_ascii_case(scheme))
    })
}

/// The web links of a text whose text isn't their address (text links): their ranges — a link's
/// runs of different styles joined — and addresses, for the tooltip. "example.com" for
/// `https://www.example.com/` is the address; "Read more" isn't.
fn shown_addresses(
    text: &str,
    links: &[(std::ops::Range<usize>, String)],
) -> Vec<(std::ops::Range<usize>, String)> {
    let mut joined: Vec<(std::ops::Range<usize>, String)> = Vec::new();
    for (range, link) in links {
        match joined.last_mut() {
            Some((last, last_link)) if last.end == range.start && last_link == link => {
                last.end = range.end
            }
            _ => joined.push((range.clone(), link.clone())),
        }
    }
    joined.retain(|(range, link)| {
        is_web_link(link) && bare_address(&text[range.clone()]) != bare_address(link)
    });
    joined
}

/// An address as it is read: without the scheme, `www.` and a closing `/`, in lower case.
fn bare_address(address: &str) -> String {
    let mut address = address.trim().to_lowercase();
    for scheme in ["https://", "http://", "mailto:"] {
        if let Some(rest) = address.strip_prefix(scheme) {
            address = rest.to_string();
            break;
        }
    }
    let address = address.strip_prefix("www.").unwrap_or(&address);
    address.trim_end_matches('/').to_string()
}

/// The text runs of rich spans: the text, its runs, the highlights (matches), the links and the
/// spoilers (byte ranges).
#[allow(clippy::type_complexity)]
fn rich_runs(
    spans: &[RichSpan],
    spoilers_open: bool,
    ui: UiColors,
) -> (
    String,
    Vec<TextRun>,
    Vec<(std::ops::Range<usize>, String)>,
    Vec<std::ops::Range<usize>>,
) {
    let mut text = String::new();
    let mut runs = Vec::new();
    let mut links = Vec::new();
    let mut spoilers = Vec::new();
    for span in spans {
        if span.text.is_empty() {
            continue;
        }
        let start = text.len();
        text.push_str(&span.text);
        let range = start..text.len();
        let mut run_font = font(if span.code {
            theme::code_font()
        } else {
            theme::UI_FONT
        });
        if span.bold {
            run_font.weight = FontWeight::SEMIBOLD;
        }
        if span.italic {
            run_font.style = FontStyle::Italic;
        }
        let hidden = span.spoiler && !spoilers_open;
        let color = if hidden {
            UiColors::tint(ui.text_muted, 0.0)
        } else if span.link.is_some() {
            ui.accent_text
        } else {
            ui.foreground
        };
        runs.push(TextRun {
            len: span.text.len(),
            font: run_font,
            color,
            // A search's match is the run's own background: gpui's delayed highlights would lay the
            // runs out again and lose the bold, the links and the code.
            background_color: if hidden {
                Some(UiColors::tint(ui.text_muted, 0.55))
            } else if span.highlight {
                Some(ui.search_match)
            } else if span.code {
                Some(UiColors::tint(ui.foreground, 0.08))
            } else {
                None
            },
            underline: (span.underline || span.link.is_some()).then(|| UnderlineStyle {
                thickness: px(1.),
                color: Some(color),
                wavy: false,
            }),
            strikethrough: span.strikethrough.then(|| StrikethroughStyle {
                thickness: px(1.),
                color: Some(color),
            }),
        });
        if let Some(link) = &span.link {
            links.push((range.clone(), link.clone()));
        }
        if span.spoiler {
            spoilers.push(range);
        }
    }
    (text, runs, links, spoilers)
}

/// A message's key in the selection's store ([`selection`] numbers its messages).
fn select_key(id: &str) -> u64 {
    use std::hash::{Hash as _, Hasher as _};
    let mut hasher = std::hash::DefaultHasher::new();
    id.hash(&mut hasher);
    hasher.finish()
}

/// The texts a message draws selectable, in drawing order: those of its `text`, `quote` and `code`
/// parts (a part's spans joined, a code block's text as it came).
fn selectable_texts(message: &Message) -> Vec<String> {
    message
        .parts
        .iter()
        .filter_map(|part| match part {
            MessagePart::Text(spans) | MessagePart::Quote(spans) => {
                Some(spans.iter().map(|span| span.text.as_str()).collect())
            }
            MessagePart::Code(code) => Some(code.text.clone()),
            _ => None,
        })
        .collect()
}

/// The message's text — `texts` (in drawing order) without the empty ones, a line break between
/// two — and the bytes of it a selection from `start` to `end` (points in `texts`) covers.
fn stretch(
    texts: &[String],
    start: selection::Point,
    end: selection::Point,
) -> (String, std::ops::Range<usize>) {
    let mut joined = String::new();
    // Where each text starts in the joined text (an empty one: where the next one would).
    let mut starts = Vec::with_capacity(texts.len());
    for text in texts {
        if !text.is_empty() && !joined.is_empty() {
            joined.push('\n');
        }
        starts.push(joined.len());
        joined.push_str(text);
    }
    let place = |point: selection::Point| match texts.get(point.text) {
        Some(text) => {
            let mut byte = starts[point.text] + point.byte.min(text.len());
            while !joined.is_char_boundary(byte) {
                byte -= 1;
            }
            byte
        }
        None => joined.len(),
    };
    let (from, to) = (place(start), place(end));
    let range = from.min(to)..to.max(from);
    (joined, range)
}

/// The selected `range` of a message's `text` as a quote (API 0.5): without the white space around
/// it, and where it starts in UTF-16 code units; none when nothing but white space is selected.
fn quote(text: &str, range: std::ops::Range<usize>) -> Option<(String, u32)> {
    let selected = &text[range.clone()];
    let trimmed = selected.trim();
    if trimmed.is_empty() {
        return None;
    }
    let start = range.start + (selected.len() - selected.trim_start().len());
    let offset = text[..start].encode_utf16().count() as u32;
    Some((trimmed.to_string(), offset))
}

/// The field's formatting (API 0.5): the Markdown marks Telegram reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mark {
    Bold,
    Italic,
    Strikethrough,
    Spoiler,
    Monospace,
}

impl Mark {
    fn kind(self) -> markup::Kind {
        match self {
            Mark::Bold => markup::Kind::Bold,
            Mark::Italic => markup::Kind::Italic,
            Mark::Strikethrough => markup::Kind::Strikethrough,
            Mark::Spoiler => markup::Kind::Spoiler,
            Mark::Monospace => markup::Kind::Code,
        }
    }

    fn marks(self) -> &'static str {
        match self {
            Mark::Bold => "**",
            Mark::Italic => "__",
            Mark::Strikethrough => "~~",
            Mark::Spoiler => "||",
            Mark::Monospace => "`",
        }
    }
}

/// A change of the field: the characters `range` become `text`, then the characters `selected`
/// of the new text are selected.
#[derive(Debug, PartialEq)]
struct FieldEdit {
    range: std::ops::Range<usize>,
    text: String,
    selected: std::ops::Range<usize>,
}

/// `mark` on the characters `selected` of `text` as the field shows them (its marks hidden):
/// taken off when all of it has it already — a span reaching past the selection keeps the rest —
/// otherwise put on all of it, joining the spans of the mark it touches. The white space at the
/// selection's ends stays outside (`**word **` isn't bold to Markdown). With nothing selected: an
/// empty pair at the caret for what is typed next (the field drops it when the caret leaves), or
/// the caret's empty pair taken away. Monospace over several lines makes a block, ``` on lines of
/// their own; code holds no other marks. What was selected stays selected.
fn format_marks(text: &str, selected: std::ops::Range<usize>, mark: Mark) -> FieldEdit {
    let chars: Vec<char> = text.chars().collect();
    let n = chars.len();
    let parsed = markup::parse(text);
    let kind = mark.kind();
    let marks = mark.marks();
    let mut hidden = vec![false; n];
    for (_, span) in &parsed.spans {
        for at in span.open.clone().chain(span.close.clone()) {
            hidden[at] = true;
        }
    }
    let (from, to) = (selected.start.min(n), selected.end.min(n));
    // The shown characters selected, from the first not blank one to the last.
    let shown: Vec<usize> = (from..to)
        .filter(|&at| !hidden[at] && !chars[at].is_whitespace())
        .collect();
    let (Some(&start), Some(&last)) = (shown.first(), shown.last()) else {
        let blank = parsed
            .spans
            .iter()
            .find(|(of, span)| *of == kind && span.open.end == from && span.close.start == from);
        if let Some((_, span)) = blank {
            let at = span.open.start;
            return FieldEdit {
                range: at..span.close.end,
                text: String::new(),
                selected: at..at,
            };
        }
        // In a span of the mark, what is typed next goes without it: the caret steps out at the
        // span's ends; in the middle the span parts there (code isn't parted, the caret leaves).
        let around = parsed
            .spans
            .iter()
            .find(|(of, span)| *of == kind && span.open.end <= from && from <= span.close.start);
        if let Some((_, span)) = around {
            let caret = if from == span.open.end {
                Some(span.open.start)
            } else if from == span.close.start || kind == markup::Kind::Code {
                Some(span.close.end)
            } else {
                None
            };
            if let Some(caret) = caret {
                return FieldEdit {
                    range: from..from,
                    text: String::new(),
                    selected: caret..caret,
                };
            }
            let caret = from + marks.chars().count();
            return FieldEdit {
                range: from..from,
                text: format!("{marks}{marks}"),
                selected: caret..caret,
            };
        }
        let caret = from + marks.chars().count();
        return FieldEdit {
            range: from..from,
            text: format!("{marks}{marks}"),
            selected: caret..caret,
        };
    };
    let end = last + 1;
    let is_shown = |at: usize| !hidden[at] && !chars[at].is_whitespace();
    let touched: Vec<&prompt_input::Span> = parsed
        .spans
        .iter()
        .filter(|(of, span)| {
            *of == kind
                && shown
                    .iter()
                    .any(|&at| span.open.end <= at && at < span.close.start)
        })
        .map(|(_, span)| span)
        .collect();
    // The characters that go, and what comes in before the selection and after it.
    let mut cut = vec![false; n];
    let cut_marks = |cut: &mut Vec<bool>, marks: std::ops::Range<usize>| {
        marks.for_each(|at| cut[at] = true);
    };
    let mut before: Option<(usize, String)> = None;
    let mut after: Option<(usize, String)> = None;
    if shown.iter().all(|&at| kind.of(parsed.each[at])) {
        // Taken off. A span's text left before the selection keeps its opening mark and is
        // closed at the selection; the text after it, likewise.
        for span in &touched {
            if kind == markup::Kind::Code {
                cut_marks(&mut cut, span.open.clone());
                cut_marks(&mut cut, span.close.clone());
                // A block's own line breaks go with its fences.
                if span.open.len() >= 3 && chars.get(span.open.end) == Some(&'\n') {
                    cut[span.open.end] = true;
                }
                if span.close.len() >= 3 && chars[..span.close.start].last() == Some(&'\n') {
                    cut[span.close.start - 1] = true;
                }
                continue;
            }
            if (span.open.end..start).any(is_shown) {
                before = Some((start, marks.to_string()));
            } else {
                cut_marks(&mut cut, span.open.clone());
            }
            if (end..span.close.start).any(is_shown) {
                after = Some((end, marks.to_string()));
            } else {
                cut_marks(&mut cut, span.close.clone());
            }
        }
    } else {
        // Put on all of it: one span over the selection and the spans of the mark it touches.
        let a = touched
            .iter()
            .map(|span| span.open.start)
            .fold(start, usize::min);
        let b = touched
            .iter()
            .map(|span| span.close.end)
            .fold(end, usize::max);
        for (of, span) in &parsed.spans {
            // Code holds no other marks.
            let inner = kind == markup::Kind::Code && a <= span.open.start && span.close.end <= b;
            if inner || (*of == kind && touched.contains(&span)) {
                cut_marks(&mut cut, span.open.clone());
                cut_marks(&mut cut, span.close.clone());
            }
        }
        let (open, close) = if kind == markup::Kind::Code && chars[start..end].contains(&'\n') {
            let before = if a > 0 && chars[a - 1] != '\n' {
                "\n"
            } else {
                ""
            };
            let after = if b < n && chars[b] != '\n' { "\n" } else { "" };
            (format!("{before}```\n"), format!("\n```{after}"))
        } else {
            (marks.to_string(), marks.to_string())
        };
        before = Some((a, open));
        after = Some((b, close));
    }
    // The stretch that changes, its new text, and where the selection lands in it.
    let first_cut = cut.iter().position(|&gone| gone).unwrap_or(start);
    let last_cut = cut.iter().rposition(|&gone| gone).map_or(end, |at| at + 1);
    let lo = before
        .as_ref()
        .map_or(start, |(at, _)| *at)
        .min(first_cut)
        .min(start);
    let hi = after
        .as_ref()
        .map_or(end, |(at, _)| *at)
        .max(last_cut)
        .max(end);
    let mut out = String::new();
    let mut position = lo;
    let mut selected = start..end;
    for at in lo..=hi {
        if let Some((_, text)) = before.as_ref().filter(|(place, _)| *place == at) {
            out.push_str(text);
            position += text.chars().count();
        }
        if at == start {
            selected.start = position;
        }
        if at == end {
            selected.end = position;
        }
        if let Some((_, text)) = after.as_ref().filter(|(place, _)| *place == at) {
            out.push_str(text);
            position += text.chars().count();
        }
        if at < hi && !cut[at] {
            out.push(chars[at]);
            position += 1;
        }
    }
    FieldEdit {
        range: lo..hi,
        text: out,
        selected,
    }
}

/// The characters `selected` of `text` as a link to `address`: `[text](address)` — the address
/// itself as the text when nothing is selected; the caret after it.
fn link_marks(text: &str, selected: std::ops::Range<usize>, address: &str) -> FieldEdit {
    let chars: Vec<char> = text.chars().collect();
    let (start, end) = (
        selected.start.min(chars.len()),
        selected.end.min(chars.len()),
    );
    let inner: String = chars[start..end].iter().collect();
    let label = if inner.trim().is_empty() {
        address
    } else {
        inner.as_str()
    };
    let link = format!("[{label}]({address})");
    let caret = start + link.chars().count();
    FieldEdit {
        range: start..end,
        text: link,
        selected: caret..caret,
    }
}

/// An invisible element of the feed that follows the mouse while a selection is dragged — over
/// other messages and out of the feed too — and ends it when the button goes up. Painted after
/// the messages, it hears the button go up before their links do: a drag that ends on a link
/// doesn't open it.
fn drag_listener(conversation: WeakEntity<Conversation>) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |_, _, window, _| {
            let moved = conversation.clone();
            window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                if phase != DispatchPhase::Bubble || event.pressed_button != Some(MouseButton::Left)
                {
                    return;
                }
                moved
                    .update(cx, |this, cx| this.drag_selection(event.position, cx))
                    .ok();
            });
            let released = conversation.clone();
            window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
                if phase != DispatchPhase::Bubble || event.button != MouseButton::Left {
                    return;
                }
                released.update(cx, |this, cx| this.end_selection(cx)).ok();
            });
        },
    )
    .absolute()
    .size_0()
    .into_any_element()
}

/// The message offers the conversation's action (API 0.5): its own list names it, or it has none.
fn offers(message: &Message, action: &RowAction) -> bool {
    message
        .actions
        .as_ref()
        .is_none_or(|ids| ids.contains(&action.id))
}

/// A message's text for Copy Text: its text, quotes and code, a part a line.
fn message_text(message: &Message) -> String {
    let spans = |spans: &[RichSpan]| {
        spans
            .iter()
            .map(|span| span.text.as_str())
            .collect::<String>()
    };
    message
        .parts
        .iter()
        .filter_map(|part| match part {
            MessagePart::Text(text) | MessagePart::Quote(text) | MessagePart::Notice(text) => {
                Some(spans(text))
            }
            MessagePart::Code(code) => Some(code.text.clone()),
            MessagePart::Link(link) => Some(link.url.clone()),
            _ => None,
        })
        .filter(|text| !text.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

/// "1,2 KB" as the file tree's sizes read.
fn file_size(bytes: u64) -> String {
    const UNITS: [&str; 4] = ["B", "KB", "MB", "GB"];
    let mut size = bytes as f64;
    let mut unit = 0;
    while size >= 1024. && unit + 1 < UNITS.len() {
        size /= 1024.;
        unit += 1;
    }
    let number = if unit == 0 || size >= 10. {
        format!("{}", size.round() as u64)
    } else {
        format!("{size:.1}")
    };
    format!("{number} {}", tr(UNITS[unit]))
}

fn unix_now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| since.as_secs() as i64)
}

/// Seconds since the epoch in the local time zone.
fn local_seconds(utc: i64) -> i64 {
    utc + crate::git::log::local_offset(utc)
}

/// Year, month, day of a day number since 1970-01-01 (Howard Hinnant's `civil_from_days`).
fn civil_date(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let year = yoe + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

/// The system's app opens a file — in a scenario with `FLUX_SCENARIO_OPEN_URL`, a line in that
/// file instead.
pub(crate) fn open_with_system(path: &Path, cx: &mut App) {
    #[cfg(feature = "scenario")]
    if let Some(file) = std::env::var_os("FLUX_SCENARIO_OPEN_URL") {
        use std::io::Write as _;
        if let Ok(mut file) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(file)
        {
            let _ = writeln!(file, "open {}", path.display());
        }
        return;
    }
    cx.open_with_system(path);
}

/// Finder (Explorer) with the file selected — in a scenario a line in `FLUX_SCENARIO_OPEN_URL`.
pub(crate) fn reveal_path(path: &Path, cx: &mut App) {
    #[cfg(feature = "scenario")]
    if let Some(file) = std::env::var_os("FLUX_SCENARIO_OPEN_URL") {
        use std::io::Write as _;
        if let Ok(mut file) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(file)
        {
            let _ = writeln!(file, "reveal {}", path.display());
        }
        return;
    }
    cx.reveal_path(path);
}

/// Where Save As… starts: the Downloads folder, else the home folder.
fn dirs_downloads() -> PathBuf {
    let home = std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
        .unwrap_or_default();
    let downloads = home.join("Downloads");
    if downloads.is_dir() { downloads } else { home }
}

/// A picture's tiny preview (a JPEG of a few dozen pixels) made as large as the picture
/// (`width` × `height`, at most [`PREVIEW_SIDE`] across; the preview's shape when unknown) and
/// blurred, as a JPEG: what the viewer shows until the full size comes.
pub(crate) fn blurred_preview(preview: &[u8], width: u32, height: u32) -> Option<Vec<u8>> {
    use image::imageops::FilterType;
    let small = image::load_from_memory(preview).ok()?;
    let (width, height) = match (width, height) {
        (0, _) | (_, 0) => (small.width().max(1) * 20, small.height().max(1) * 20),
        size => size,
    };
    let scale = (PREVIEW_SIDE / width.max(height) as f32).min(1.);
    let (width, height) = (
        ((width as f32 * scale) as u32).max(1),
        ((height as f32 * scale) as u32).max(1),
    );
    // Up in two steps, soft both times: a tenth of the size blurred, then the whole.
    let middle = small
        .resize_exact(
            (width / 10).max(1),
            (height / 10).max(1),
            FilterType::Triangle,
        )
        .blur(1.5);
    let large = image::DynamicImage::ImageRgb8(
        middle
            .resize_exact(width, height, FilterType::Triangle)
            .to_rgb8(),
    );
    let mut bytes = std::io::Cursor::new(Vec::new());
    large.write_to(&mut bytes, image::ImageFormat::Jpeg).ok()?;
    Some(bytes.into_inner())
}

/// A pasted picture saved as a PNG file in the temporary folder (the field sends paths).
fn save_pasted(image: &gpui::Image) -> Option<PathBuf> {
    let folder = std::env::temp_dir().join("flux-pasted");
    std::fs::create_dir_all(&folder).ok()?;
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| since.as_millis());
    let path = folder.join(format!("pasted-{stamp}.png"));
    if image.format == gpui::ImageFormat::Png {
        std::fs::write(&path, &image.bytes).ok()?;
    } else {
        let decoded = image::load_from_memory(&image.bytes).ok()?;
        decoded
            .save_with_format(&path, image::ImageFormat::Png)
            .ok()?;
    }
    Some(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pictures_fit_their_box_and_never_grow() {
        assert_eq!(fit(1000, 500, 360., 360.), (360., 180.));
        assert_eq!(fit(100, 50, 360., 360.), (100., 50.));
        assert_eq!(fit(500, 1000, 360., 360.), (180., 360.));
        assert_eq!(fit(0, 0, 360., 360.), (240., 180.));
    }

    #[test]
    fn views_read_as_short_counts() {
        assert_eq!(short_count(0), "0");
        assert_eq!(short_count(950), "950");
        assert_eq!(short_count(1_000), "1K");
        assert_eq!(short_count(1_249), "1.2K");
        assert_eq!(short_count(12_345), "12K");
        assert_eq!(short_count(999_999), "999K");
        assert_eq!(short_count(1_500_000), "1.5M");
    }

    #[test]
    fn days_and_sizes_read_as_people_write_them() {
        assert_eq!(civil_date(0), (1970, 1, 1));
        assert_eq!(civil_date(20_774), (2026, 11, 17));
        assert_eq!(file_size(1200), "1.2 KB");
        assert_eq!(file_size(512), "512 B");
    }

    #[test]
    fn rich_spans_make_runs_links_and_spoilers() {
        let span = |text: &str| RichSpan {
            text: text.to_string(),
            bold: false,
            italic: false,
            underline: false,
            strikethrough: false,
            code: false,
            spoiler: false,
            highlight: false,
            link: None,
        };
        let spans = vec![
            span("see "),
            RichSpan {
                link: Some("https://example.com".into()),
                ..span("this")
            },
            RichSpan {
                spoiler: true,
                ..span(" secret")
            },
        ];
        let ui = Theme::flux_night().ui;
        let (text, runs, links, spoilers) = rich_runs(&spans, false, ui);
        assert_eq!(text, "see this secret");
        assert_eq!(runs.len(), 3);
        assert_eq!(links, vec![(4..8, "https://example.com".to_string())]);
        assert_eq!(spoilers, vec![8..15]);
    }

    #[test]
    fn text_links_show_their_address_and_addresses_do_not() {
        let text = "Read more, example.com, Bold link, @anna";
        let links = vec![
            (0..9, "https://evil.example/".to_string()),
            (11..22, "https://www.example.com/".to_string()),
            (24..28, "https://site.org".to_string()),
            (28..33, "https://site.org".to_string()),
            (35..40, "fluxgram:mention/anna".to_string()),
        ];
        assert_eq!(
            shown_addresses(text, &links),
            vec![
                (0..9, "https://evil.example/".to_string()),
                (24..33, "https://site.org".to_string()),
            ]
        );
        assert!(is_web_link("HTTPS://example.com"));
        assert!(is_web_link("mailto:anna@example.com"));
        assert!(!is_web_link("tg://resolve?domain=anna"));
        assert!(!is_web_link("fluxgram:user/101"));
    }

    fn point(text: usize, byte: usize) -> selection::Point {
        selection::Point { text, byte }
    }

    #[test]
    fn a_selection_is_a_stretch_of_the_texts_joined_by_line_breaks() {
        let texts = [
            "Hello world".to_string(),
            String::new(),
            "fn main() {}".into(),
        ];
        let (text, range) = stretch(&texts, point(0, 6), point(2, 2));
        assert_eq!(text, "Hello world\nfn main() {}");
        assert_eq!(&text[range.clone()], "world\nfn");
        assert_eq!(quote(&text, range), Some(("world\nfn".to_string(), 6)));
        // Backwards, and ending in the empty text: up to the end of the one before it.
        let (text, range) = stretch(&texts, point(1, 0), point(0, 6));
        assert_eq!(&text[range], "world");
        // White space around a quote stays out; the place counts UTF-16 code units.
        let texts = ["Привет, 🌍 мир ".to_string()];
        let start = texts[0].find('🌍').unwrap() - 1;
        let (text, range) = stretch(&texts, point(0, start), point(0, texts[0].len()));
        assert_eq!(quote(&text, range), Some(("🌍 мир".to_string(), 8)));
        let (text, range) = stretch(&texts, point(0, 13), point(0, 14));
        assert_eq!(quote(&text, range), None);
        // A place inside a character goes back to its start.
        let (text, range) = stretch(&texts, point(0, 7), point(0, 8));
        assert_eq!(&text[range], "в");
    }

    #[test]
    fn formatting_wraps_the_selection_in_markdown_marks() {
        let edit = |range, text: &str, selected| FieldEdit {
            range,
            text: text.to_string(),
            selected,
        };
        assert_eq!(
            format_marks("make it bold", 8..12, Mark::Bold),
            edit(8..12, "**bold**", 10..14)
        );
        // Again: the marks go.
        assert_eq!(
            format_marks("make it **bold**", 10..14, Mark::Bold),
            edit(8..16, "bold", 8..12)
        );
        // The field hides the marks: a bold word selected takes them with it.
        assert_eq!(
            format_marks("make it **bold**", 8..16, Mark::Bold),
            edit(8..16, "bold", 8..12)
        );
        // A part of a span: the rest keeps the mark.
        assert_eq!(
            format_marks("**abcd**", 3..5, Mark::Bold),
            edit(3..5, "**bc**", 5..7)
        );
        // Over a span and past it: one span.
        assert_eq!(
            format_marks("**ab**cd", 3..7, Mark::Bold),
            edit(0..7, "**abc**", 3..5)
        );
        // At the caret, and around the words only; the caret's empty pair goes again.
        assert_eq!(
            format_marks("ab", 1..1, Mark::Italic),
            edit(1..1, "____", 3..3)
        );
        assert_eq!(
            format_marks("x ****", 4..4, Mark::Bold),
            edit(2..6, "", 2..2)
        );
        // In a bold word with nothing selected: out of it at its end, parted in its middle.
        assert_eq!(
            format_marks("**ab**", 4..4, Mark::Bold),
            edit(4..4, "", 6..6)
        );
        assert_eq!(
            format_marks("**ab**", 3..3, Mark::Bold),
            edit(3..3, "****", 5..5)
        );
        // Code off: inline, and a block with its fences' line breaks.
        assert_eq!(
            format_marks("run `ls`", 4..8, Mark::Monospace),
            edit(4..8, "ls", 4..6)
        );
        assert_eq!(
            format_marks("```\na\n```", 0..9, Mark::Monospace),
            edit(0..9, "a", 0..1)
        );
        assert_eq!(
            format_marks("a word ", 2..7, Mark::Strikethrough),
            edit(2..6, "~~word~~", 4..8)
        );
        assert_eq!(
            format_marks("пароль 42", 7..9, Mark::Spoiler),
            edit(7..9, "||42||", 9..11)
        );
        assert_eq!(
            format_marks("run ls", 4..6, Mark::Monospace),
            edit(4..6, "`ls`", 5..7)
        );
        // Several lines of code: a block on lines of its own.
        assert_eq!(
            format_marks("x\nline1\nline2", 2..13, Mark::Monospace),
            edit(2..13, "```\nline1\nline2\n```", 6..17)
        );
        assert_eq!(
            format_marks("say a\nb now", 4..7, Mark::Monospace),
            edit(4..7, "\n```\na\nb\n```\n", 9..12)
        );
        assert_eq!(
            link_marks("see docs", 4..8, "https://x.y"),
            edit(4..8, "[docs](https://x.y)", 23..23)
        );
        assert_eq!(
            link_marks("go ", 3..3, "https://x.y"),
            edit(3..3, "[https://x.y](https://x.y)", 29..29)
        );
    }

    #[test]
    fn media_downloads_and_avatars_preserve_message_layout() {
        use flux_plugin::api::ui::{MessageAuthor, VideoSpec, VoiceSpec};

        let base_photo = ImageSpec {
            path: None,
            full: None,
            preview: Some(vec![1, 2, 3]),
            width: 1280,
            height: 960,
            shape: ImageShape::Rounded,
            play: false,
            label: None,
            progress: Some(0.4),
            animation: None,
        };
        let mut a = Message {
            id: "1".into(),
            order: 1,
            outgoing: false,
            author: Some(MessageAuthor {
                name: "Anna".into(),
                color: 1,
                avatar: Some(AvatarSpec {
                    image: None,
                    initials: "A".into(),
                    color: 1,
                }),
            }),
            date: 1_700_000_000,
            edited: false,
            delivery: Some(Delivery::Sent),
            forwarded: None,
            reply: None,
            parts: vec![
                MessagePart::Image(base_photo.clone()),
                MessagePart::Video(VideoSpec {
                    kind: VideoKind::Video,
                    poster: base_photo.clone(),
                    path: None,
                    duration: 15,
                    autoplay: false,
                    unheard: true,
                }),
                MessagePart::Voice(VoiceSpec {
                    path: None,
                    duration: 9,
                    waveform: vec![5, 10],
                    progress: Some(0.5),
                    unheard: true,
                }),
            ],
            reactions: Vec::new(),
            actions: None,
            views: None,
            topic: None,
            sponsored: None,
            keyboard: Vec::new(),
        };

        // Downloading photo, full-size photo, video poster, video file, voice file, avatar,
        // delivery receipt, and unheard flags must keep `layout_same` true.
        let mut b = a.clone();
        b.delivery = Some(Delivery::Read);
        b.author.as_mut().unwrap().avatar.as_mut().unwrap().image = Some("/tmp/av.jpg".into());
        if let MessagePart::Image(spec) = &mut b.parts[0] {
            spec.path = Some("/tmp/photo.jpg".into());
            spec.full = Some("/tmp/photo_full.jpg".into());
            spec.preview = None;
            spec.progress = None;
        }
        if let MessagePart::Video(spec) = &mut b.parts[1] {
            spec.poster.path = Some("/tmp/thumb.jpg".into());
            spec.poster.progress = None;
            spec.path = Some("/tmp/vid.mp4".into());
            spec.unheard = false;
        }
        if let MessagePart::Voice(spec) = &mut b.parts[2] {
            spec.path = Some("/tmp/voice.ogg".into());
            spec.progress = None;
            spec.unheard = false;
        }
        assert!(layout_same(&a, &b));

        // Changing photo dimensions, adding caption text, or editing changes layout.
        let mut c = b.clone();
        if let MessagePart::Image(spec) = &mut c.parts[0] {
            spec.height = 720;
        }
        assert!(!layout_same(&b, &c));

        a.edited = true;
        assert!(!layout_same(&a, &b));
    }
}
