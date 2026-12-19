use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Instant;

use flux_plugin::api::ui::{ConversationSpec, History, Message, MessageEdit, MessageQuote};
use gpui::{Bounds, Entity, FocusHandle, ListState, Pixels, SharedString, Subscription, Task};

use crate::base::prompt_input::PromptInput;
use crate::base::selection::{self, Selection};
use crate::plugins::model::conversation::view::TranscriptOverlay;
use crate::plugins::ui::conversation::view::{Code, Menu, Sight, Viewer};
use crate::plugins::ui::conversation::{media, panel, poll, reactions, selecting, suggest};

pub struct Conversation {
    pub(in crate::plugins::ui::conversation) plugin: SharedString,
    pub(in crate::plugins::ui::conversation) spec: ConversationSpec,
    /// The title of the view's header (a chat's name): who a one-to-one chat's messages without
    /// an author are from.
    pub(in crate::plugins::ui::conversation) title: Option<SharedString>,
    /// The messages by id.
    pub(in crate::plugins::ui::conversation) messages: HashMap<String, Message>,
    /// The ids in the feed's order (by `order`, then by id).
    pub(in crate::plugins::ui::conversation) order: Vec<String>,
    pub(in crate::plugins::ui::conversation::view) list: ListState,
    pub(in crate::plugins::ui::conversation::view) older: History,
    pub(in crate::plugins::ui::conversation::view) newer: History,
    /// `load-older` (`load-newer`) went out in this state of the history.
    pub(in crate::plugins::ui::conversation::view) asked_older: bool,
    pub(in crate::plugins::ui::conversation::view) asked_newer: bool,
    pub(in crate::plugins::ui::conversation::view) unread_from: Option<String>,
    /// The feed had messages: the first fill opened at `unread-from`.
    pub(in crate::plugins::ui::conversation::view) filled: bool,
    /// The quote over the field.
    pub(in crate::plugins::ui::conversation::view) reply_to: Option<MessageQuote>,
    /// The message the field edits (`editing`): its bar over the field, ↵ saves it.
    pub(in crate::plugins::ui::conversation::view) editing: Option<MessageEdit>,
    /// A quote or an edit came over the field: the next frame gives it the keyboard (when the
    /// window is the active one).
    pub(in crate::plugins::ui::conversation) take_keyboard: bool,
    pub(in crate::plugins::ui::conversation) input: Entity<PromptInput>,
    pub(in crate::plugins::ui::conversation::view) attachments: Vec<PathBuf>,
    /// The text the plugin put in the field last (`draft`): not echoed as `draft-changed`.
    pub(in crate::plugins::ui::conversation::view) plugin_draft: Option<String>,
    pub(in crate::plugins::ui::conversation::view) draft_timer: Option<Task<()>>,
    pub(in crate::plugins::ui::conversation::view) sight: Rc<RefCell<Sight>>,
    /// The last `visible` sent, when, and the one waiting for its turn. None while the user can't
    /// see the conversation: the range goes again when they can.
    pub(in crate::plugins::ui::conversation::view) visible_sent: Option<(String, String)>,
    /// In sight: the window shown, the tab the active one ([`Conversation::set_shown`]).
    pub(in crate::plugins::ui::conversation) shown: bool,
    pub(in crate::plugins::ui::conversation::view) visible_at: Option<Instant>,
    pub(in crate::plugins::ui::conversation::view) visible_timer: Option<Task<()>>,
    /// The newest message is on screen: no jump-to-bottom button.
    pub(in crate::plugins::ui::conversation::view) at_bottom: bool,
    pub(in crate::plugins::ui::conversation::view) revealed: Option<(String, Instant)>,
    /// Spoilers the user opened: (message, part).
    pub(in crate::plugins::ui::conversation::view) open_spoilers: HashSet<(String, usize)>,
    pub(in crate::plugins::ui::conversation::view) code: HashMap<(String, usize), Code>,
    /// The selected part of a message's text: the message, and the selection in the texts it
    /// draws ([`selection`], by the message's [`select_key`](crate::plugins::model::conversation::view::select_key)).
    pub(in crate::plugins::ui::conversation) selection: Option<(String, Selection)>,
    /// The texts of the messages drawn lately and where they were laid out: the mouse finds its
    /// place in them.
    pub(in crate::plugins::ui::conversation::view) drawn: selection::Drawn,
    /// Frames drawn: the texts of a frame replace those of the frame before.
    pub(in crate::plugins::ui::conversation::view) frame: u64,
    pub(in crate::plugins::ui::conversation::view) viewer: Option<Viewer>,
    /// Where the field was drawn last: its menu from the keyboard opens there.
    pub(in crate::plugins::ui::conversation) field_bounds:
        Rc<std::cell::Cell<Option<Bounds<Pixels>>>>,
    pub(in crate::plugins::ui::conversation::view) menu: Option<Menu>,
    /// The players of the voice messages, videos and animated stickers (part 4).
    pub(in crate::plugins::ui::conversation) media: media::Media,
    /// The field's panel of emoji, stickers and GIFs (part 4).
    pub(in crate::plugins::ui::conversation) panel: panel::Panel,
    /// The bar of the pinned message over the feed (part 5).
    pub(in crate::plugins::ui::conversation) pinned: Option<flux_plugin::api::ui::PinnedSpec>,
    /// The field's suggestions for "@" and "/" (part 5).
    pub(in crate::plugins::ui::conversation) suggest: suggest::Suggest,
    /// A bot's keyboard over the field (part 5), and whether it shows (the field's ⌨).
    pub(in crate::plugins::ui::conversation) reply_keyboard:
        Option<flux_plugin::api::ui::ReplyKeyboard>,
    pub(in crate::plugins::ui::conversation) keyboard_open: bool,
    /// The messages selected while selecting them (part 5): the selection's bar in place of the
    /// field.
    pub(in crate::plugins::ui::conversation) selecting: Option<selecting::Selecting>,
    /// The messages to forward (part 5): their bar over the field, ↵ sends even with no text.
    pub(in crate::plugins::ui::conversation::view) forwarding: Option<MessageQuote>,
    /// What the user checked in the polls and the quizzes' explanations opened (part 5).
    pub(in crate::plugins::ui::conversation) polls: poll::Polls,
    /// The row of reactions open over a message's ☺ (part 5).
    pub(in crate::plugins::ui::conversation) reacting: Option<reactions::Reacting>,
    /// Where Send was drawn last: its menu opens above it (part 5).
    pub(in crate::plugins::ui::conversation::view) send_bounds:
        Rc<std::cell::Cell<Option<Bounds<Pixels>>>>,
    /// Transcript overlays for voice and round-video messages by message id (API 0.10).
    pub(in crate::plugins::ui::conversation::view) transcripts: HashMap<String, TranscriptOverlay>,
    /// Last column width used to lay out items: a change from the first-frame default remeasures.
    pub(in crate::plugins::ui::conversation::view) last_column: f32,
    pub(in crate::plugins::ui::conversation) focus_handle: FocusHandle,
    pub(in crate::plugins::ui::conversation::view) _subscriptions: Vec<Subscription>,
}
