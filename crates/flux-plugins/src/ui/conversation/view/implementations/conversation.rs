use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use flux_plugin::api::events::UiEvent;
use flux_plugin::api::ui::{
    ConversationChange, ConversationSpec, History, Message, MessagePart, MessageQuote,
};
use gpui::prelude::*;
use gpui::{
    App, Bounds, Context, EventEmitter, FocusHandle, Focusable, ListAlignment, ListOffset,
    ListState, MouseButton, MouseDownEvent, Pixels, Render, SharedString, Window, div, px,
};

use crate::base::context_menu::ContextMenu;
use crate::base::prompt_input::PromptInput;
use crate::base::selection::{self};
use crate::base::theme::Theme;
use crate::model::conversation::view::{
    code_parts_changed, insertion_index, layout_same, selectable_texts, styling,
};
use crate::ui::conversation::view::{
    COLUMN_PADDING, COLUMN_WIDTH, CONTEXT, Conversation, ConversationEvent, window_active,
};
use crate::ui::conversation::{keyboard, media, panel, poll};

/// Two tall screens are laid out above and below what is seen so fast scrolling past photos and
/// videos never hits unmeasured zero-height items.
const OVERDRAW: f32 = 2000.;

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
            action_bounds: Rc::default(),
            send_bounds: Rc::default(),
            transcripts: HashMap::new(),
            last_column: COLUMN_WIDTH - 2. * COLUMN_PADDING,
            over_field: Vec::new(),
            title: None,
            focus_handle: cx.focus_handle(),
            _subscriptions: subscriptions,
        }
    }

    /// Where the field was drawn last (part 5): a plugin's picker opens above it.
    pub fn field_bounds(&self) -> Rc<std::cell::Cell<Option<Bounds<Pixels>>>> {
        self.field_bounds.clone()
    }

    /// Where the field's leading action was drawn last: a plugin's menu opens above it.
    pub fn action_bounds(&self) -> Rc<std::cell::Cell<Option<Bounds<Pixels>>>> {
        self.action_bounds.clone()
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

    pub(in crate::ui::conversation) fn emit(&self, event: UiEvent, cx: &mut Context<Self>) {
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
                ConversationChange::Clear => self.clear(),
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
                ConversationChange::UnreadFrom(id) => self.set_unread_from(id),
                ConversationChange::Reveal(id) => self.reveal(&id),
                ConversationChange::ReplyTo(quote) => self.set_reply(quote, cx),
                ConversationChange::Forwarding(quote) => self.set_forwarding(quote, cx),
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

    fn clear(&mut self) {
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

    /// The line moves: the messages it leaves and comes to are measured again.
    fn set_unread_from(&mut self, id: Option<String>) {
        let before = std::mem::replace(&mut self.unread_from, id);
        for id in before.iter().chain(self.unread_from.clone().iter()) {
            if let Some(ix) = self.position(id) {
                self.remeasure(ix);
            }
        }
    }

    /// Replying leaves an edit, as the messengers do, and a forwarding (part 5).
    fn set_reply(&mut self, quote: Option<MessageQuote>, cx: &mut Context<Self>) {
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

    /// Forwarding (part 5) leaves the quote being answered and an edit.
    fn set_forwarding(&mut self, quote: Option<MessageQuote>, cx: &mut Context<Self>) {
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
        let ix = insertion_index(&self.messages, &self.order, &message, &id);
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
        let feed = self.render_feed(ui, cx);
        // A quote or an edit the plugin put over the field: the field takes the keyboard — only in
        // the active window (the user may work in another one).
        if std::mem::take(&mut self.take_keyboard) && window_active(window) {
            window.focus(&self.input.focus_handle(cx));
        }
        let over_field = self.render_over_field(ui);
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
        // A bot's keyboard (part 5) between the feed and the field; not while selecting.
        let keyboard = self
            .selecting
            .is_none()
            .then(|| self.render_reply_keyboard(ui, cx))
            .flatten();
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
            .on_action(cx.listener(Self::open_part))
            .on_action(cx.listener(Self::reveal_part))
            .on_action(cx.listener(Self::save_part_as))
            // A press elsewhere (one on a message's text starts a new selection) clears it.
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _: &MouseDownEvent, _, cx| {
                    if this.selection.take().is_some() {
                        cx.notify();
                    }
                }),
            )
            .on_key_down(cx.listener(Self::type_on))
            .children(pinned)
            .children(playing)
            .child(feed)
            .children(over_field)
            .children(keyboard)
            .children(composer)
            // The row of reactions over a message's ☺ (part 5).
            .children(self.render_reactions_row(window, cx))
            .child(ContextMenu::slot(
                "fg-message-menu",
                self.menu.as_ref().map(|open| (&open.menu, open.position)),
            ))
    }
}
