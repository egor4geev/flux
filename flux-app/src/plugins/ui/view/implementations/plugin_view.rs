use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::rc::Rc;
use std::time::{Duration, Instant};

use flux_plugin::api::events::{UiEvent, UiInput};
use flux_plugin::api::ui::{
    BadgeSpec, ButtonSpec, ConversationSpec, Element, ElementKind, GallerySpec, HeaderSpec,
    ImageSpec, Property, TextFieldSpec, ToggleSpec, ToggleStyle, Tone, TreeRow, TreeSpec, View,
};
use gpui::prelude::*;
use gpui::{
    AnyElement, App, Bounds, ClickEvent, Context, CursorStyle, DragMoveEvent, ElementId, Entity,
    EventEmitter, FocusHandle, Focusable, FontWeight, IntoElement, MouseButton, MouseDownEvent,
    Pixels, Render, ScrollHandle, ScrollStrategy, SharedString, TextRun, Window, div, px, relative,
    uniform_list,
};

use crate::base::components::{self as ui, CheckState, GAP, RADIUS_SM};
use crate::base::icons::{self, IconName, icon, plugin_icon};
use crate::base::input::{InputEvent, TextInput};
use crate::base::notifications::{Progress, progress_bar};
use crate::base::prompt_input::{PromptInput, PromptInputEvent};
use crate::base::theme::{self, Theme, UiColors};
use crate::base::{markdown, motion};
use crate::frame::notifications_panel::Hide;
use crate::i18n::tr;
use crate::plugins::conversation::{Conversation, ConversationEvent};
use crate::plugins::gallery::{Gallery, GalleryEvent};
use crate::plugins::ui::view::{
    Activate, CARD_DETAIL_LINE, CARD_GAP, CARD_LINE_HEIGHT, CARD_PADDING_Y, CARD_SUBTITLE_LINE,
    CARD_TAGS_GAP, CARD_TAGS_LINE, CONTEXT, CancelField, Chrome, Collapse, DraggedEdge, Expand,
    FIELD_CONTEXT, Field, FieldInput, Find, FindNext, FindPrevious, FocusNextField,
    FocusPreviousField, LINES_CONTEXT, MAX_DEPTH, Markdown, NewLine, Parent, PluginView,
    PluginViewEvent, ROW_ACTION_HEIGHT, RowMotion, RowsLook, RunRowAction, SelectFirst, SelectLast,
    SelectNext, SelectNextPage, SelectPrevious, SelectPreviousPage, SubmitField, TreeMove,
    TreeState, Visible, another_screen, came_in, count_pill, cut_spans, cut_to, empty_state,
    fitting_tags, holds_cards, holds_tree, in_sight, indent_guides, label_column_width,
    mention_mark, own_axis_only, record_area, resize_handle, selection_colors, single_line, styled,
    tag_badge, text_button_with_icon, tone_color,
};

/// A multi-line field grows with its text up to this many rows, then scrolls.
const MAX_FIELD_ROWS: usize = 6;

const HEADER_HEIGHT: f32 = 40.;

/// An `avatar` element (API 0.5): the size of a chat header's.
const HEADER_AVATAR: f32 = 36.;

/// A `header` element's (API 0.5): a chat's over its feed, a profile's large one.
const HEADER_ELEMENT_AVATAR: f32 = 34.;

const PROFILE_AVATAR: f32 = 72.;

/// A row of two lines (API 0.5, a list of chats): its avatar, its height with the gap under it.
const TWO_LINE_AVATAR: f32 = 40.;

pub(in crate::plugins::ui::view) const TWO_LINE_HEIGHT: f32 = 60.;

/// An avatar in place of a list row's icon.
const ROW_AVATAR: f32 = 18.;

/// The "@" of a chat where the user is mentioned (API 0.5): beside a two-line row's unread count
/// (as tall as it), and a smaller one in a list row or on a card.
const MENTION_SIZE: f32 = 18.;

const MENTION_SMALL: f32 = 15.;

/// The text of a two-line row fades out under its buttons over this width.
const ROW_ACTIONS_FADE: f32 = 24.;

/// Rows of a tree, as in the file tree: inset from the island's edges, the highlight is a rounded
/// box inside the row.
pub(in crate::plugins::ui::view) const ROW_HEIGHT: f32 = 26.;

const ROW_INSET: f32 = 6.;

pub(in crate::plugins::ui::view) const CHEVRON_WIDTH: f32 = 16.;

const CHEVRON_SIZE: f32 = 12.;

const ICON_GAP: f32 = 2.;

const LABEL_GAP: f32 = 6.;

/// A row's label keeps this much while there is room: the detail gives way before it.
const LABEL_MIN_WIDTH: f32 = 48.;

/// How much faster than the label a row's detail shrinks in a narrow row.
const DETAIL_SHRINK: f32 = 1000.;

const TEXT_SIZE: f32 = 13.;

/// Text, fields and buttons line up with the title.
const CONTENT_INSET: f32 = ROW_INSET + 8.;

/// The toolbar: a row of buttons under the title.
const TOOLBAR_HEIGHT: f32 = 34.;

/// Between the items of a toolbar: a dropdown, a checkbox and a button don't touch.
const TOOLBAR_GAP: f32 = 6.;

/// Between the blocks of a column, as the paragraphs of the Notifications window and the chat.
const BLOCK_GAP: f32 = 10.;

/// Between the items of a row; a row that doesn't fit wraps, its lines this far apart.
const ROW_GAP: f32 = 8.;

const ROW_LINE_GAP: f32 = 6.;

/// Around a divider in a column: the blocks' gap and this more on each side — a new section.
const DIVIDER_MARGIN: f32 = 4.;

/// A property's row (API 0.3): its least height, the vertical padding, the gap between the
/// label's column and the value, and between rows.
const PROPERTY_ROW_HEIGHT: f32 = 28.;

const PROPERTY_PADDING_Y: f32 = 4.;

const PROPERTY_COLUMN_GAP: f32 = 12.;

const PROPERTY_ROW_GAP: f32 = 1.;

/// The labels' column takes at most this share of the list's width; a longer label truncates.
pub(in crate::plugins::ui::view) const PROPERTY_LABEL_SHARE: f32 = 0.4;

/// The labels' column is at least this wide (a list of short labels still lines its values up
/// with the other lists of the window).
pub(in crate::plugins::ui::view) const PROPERTY_LABEL_MIN_WIDTH: f32 = 72.;

/// A tab's content keeps this far from the editor island's edges.
const TAB_PADDING: f32 = GAP;

/// A dialog's content lines up with its title: the frame's padding less the elements' inset.
const DIALOG_PADDING: f32 = 20. - CONTENT_INSET;

/// The gap between the cards of two-line rows in a Settings block.
const SETTINGS_ROW_GAP: f32 = 8.;

/// Row hover group: the box is highlighted when the mouse is over the row, including its insets.
const ROW_GROUP: &str = "plugin-tree-row";

const CARD_PADDING_X: f32 = 12.;

pub(in crate::plugins::ui::view) const TAG_GAP: f32 = 4.;

/// A list row shows this many tags, then "+N".
const LIST_TAGS: usize = 2;

const ROW_ACTION_GAP: f32 = 4.;

/// A board's column (a column holding a tree of cards, in a row): a lane under its cards.
const LANE_PADDING: f32 = 6.;

/// A column of cards in a row of them is never narrower: the row scrolls sideways instead.
const CARD_COLUMN_MIN_WIDTH: f32 = 220.;

const DEFAULT_PAGE_ROWS: usize = 20;

/// How long after a click its `activated` counts as the reason of the plugin's `editors.open`.
const CLICK_OPEN_WINDOW: Duration = Duration::from_secs(2);

impl EventEmitter<PluginViewEvent> for PluginView {}

impl PluginView {
    /// The window's title (`ui.set-title`): its header; its tab, in the editor.
    pub fn set_title(&mut self, title: SharedString, cx: &mut Context<Self>) {
        self.title = title;
        cx.notify();
    }

    /// Its conversations (the memory report counts their media).
    pub(crate) fn conversations(&self) -> impl Iterator<Item = &Entity<Conversation>> {
        self.conversations
            .values()
            .map(|(conversation, _)| conversation)
    }

    /// The plugin's changes of a `conversation` element of the view (API 0.5); dropped when the
    /// view has no such element (yet).
    pub fn update_conversation(
        &mut self,
        element: &str,
        changes: Vec<flux_plugin::api::ui::ConversationChange>,
        cx: &mut Context<Self>,
    ) {
        if let Some((conversation, _)) = self.conversations.get(element) {
            conversation.update(cx, |conversation, cx| conversation.apply(changes, cx));
        }
    }

    /// Sets or updates transcript overlays on conversation messages (API 0.10).
    pub fn conversation_transcript(
        &mut self,
        element: &str,
        items: Vec<flux_plugin::api::ui::MessageTranscript>,
        cx: &mut Context<Self>,
    ) {
        if let Some((conversation, _)) = self.conversations.get(element) {
            conversation.update(cx, |conversation, cx| {
                conversation.apply_transcripts(items, cx)
            });
        }
    }

    /// Clears transcript overlays for the given message ids (API 0.10).
    pub fn conversation_transcript_clear(
        &mut self,
        element: &str,
        messages: &[String],
        cx: &mut Context<Self>,
    ) {
        if let Some((conversation, _)) = self.conversations.get(element) {
            conversation.update(cx, |conversation, cx| {
                conversation.clear_transcripts(messages, cx)
            });
        }
    }

    /// The window's title: its header, its tab.
    pub fn title(&self) -> SharedString {
        self.title.clone()
    }

    /// The tool window `window` of the plugin `plugin`, empty until the plugin sets a view.
    pub fn new(
        plugin: SharedString,
        window: SharedString,
        title: SharedString,
        width: ui::RightIslandWidth,
        chrome: Chrome,
        cx: &mut Context<Self>,
    ) -> Self {
        Self {
            plugin,
            window,
            title,
            chrome,
            view: None,
            width,
            visible: false,
            focus_handle: cx.focus_handle(),
            resizing: false,
            fields: HashMap::new(),
            trees: HashMap::new(),
            active_tree: None,
            markdown: HashMap::new(),
            conversations: HashMap::new(),
            conversation_fields: HashMap::new(),
            galleries: HashMap::new(),
            holds_gallery: false,
            toggled: HashMap::new(),
            holds_tree: Vec::new(),
            holds_cards: Vec::new(),
            label_widths: HashMap::new(),
            property_texts: HashMap::new(),
            scroll: ScrollHandle::new(),
            click_opened: None,
            element_bounds: Rc::new(RefCell::new(HashMap::new())),
            content_bounds: Rc::new(std::cell::Cell::new(None)),
            focused_field: None,
            refocus: false,
            screen_since: None,
            hears_cancel: false,
        }
    }

    /// The plugin is built for API 0.5 or later: Esc in a field is its `cancelled`.
    pub fn set_hears_cancel(&mut self, hears: bool) {
        self.hears_cancel = hears;
    }

    /// `ui.focus` (API 0.5): the keyboard to the text field `element`; false — no such field.
    pub fn focus_field(
        &mut self,
        element: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(field) = self.fields.get(element) else {
            return false;
        };
        let handle = field.input.focus_handle(cx);
        window.focus(&handle);
        cx.notify();
        true
    }

    /// Esc in a text field: the plugin's `cancelled` in a tool window or a tab (API 0.5); in a
    /// dialog, a Settings block or an older plugin's window, Flux's own Esc.
    fn cancel_field(&mut self, id: &str, cx: &mut Context<Self>) {
        if !self.hears_cancel || matches!(self.chrome, Chrome::Dialog | Chrome::Settings) {
            cx.propagate();
            return;
        }
        self.emit(id, UiEvent::Cancelled, cx);
    }

    /// Where the element `element` was drawn last; none while the window is hidden, the element
    /// isn't in the view or is scrolled out of sight (part 10.3: a plugin's picker under it — the
    /// window's anchor then).
    ///
    /// A property of a `properties` list is named "<list>/<property>" (API 0.3), a row of a tree
    /// "<tree>/<row key>" (API 0.5): its row, or the list when the row hasn't been drawn yet (or
    /// is scrolled away).
    pub fn element_bounds(&self, element: &str) -> Option<Bounds<Pixels>> {
        if !self.visible {
            return None;
        }
        // A conversation's field (part 5).
        if let Some(field) = element
            .strip_suffix("/field")
            .and_then(|conversation| self.conversation_fields.get(conversation))
        {
            let bounds = field.get()?;
            let area = self.content_bounds.get()?;
            return in_sight(bounds, area).then_some(bounds);
        }
        let drawn = self.element_bounds.borrow();
        let bounds = drawn.get(element).copied().or_else(|| {
            let (list, _) = element.split_once('/')?;
            drawn.get(list).copied()
        })?;
        let area = self.content_bounds.get()?;
        in_sight(bounds, area).then_some(bounds)
    }

    /// A click (not ↵, not a double click) has just opened a row: the file the plugin opens in
    /// answer keeps the keyboard in this window.
    pub fn opened_by_click(&self) -> bool {
        self.click_opened
            .is_some_and(|at| at.elapsed() < CLICK_OPEN_WINDOW)
    }

    /// The plugin's new content. Elements keep their state by id: what the user typed into a field
    /// (unless the plugin changes the field's text), the expanded and the selected rows of a tree,
    /// its scroll.
    ///
    /// Another screen fades in as a whole. On the same one, the rows that came unfold and a card
    /// moved to another column slides in from its side ([`Arrival`](crate::plugins::ui::view::Arrival)) — not at a tree's first rows,
    /// not while the user types into a field of the view (a filter: nothing on the path of input
    /// animates), not in a hidden window.
    pub fn set_view(&mut self, mut view: View, cx: &mut Context<Self>) {
        let animate = motion::enabled();
        let screen = self
            .view
            .as_ref()
            .is_some_and(|before| another_screen(before, &view));
        if screen && animate {
            self.screen_since = Some(Instant::now());
        }
        let arrivals = animate && !screen && self.visible && self.focused_field.is_none();
        let columns = if arrivals {
            self.card_columns()
        } else {
            HashMap::new()
        };
        let now = Instant::now();
        self.holds_gallery = view
            .elements
            .iter()
            .any(|element| matches!(element.kind, ElementKind::Gallery(_)));
        let fields_before: HashSet<String> = self.fields.keys().cloned().collect();
        // The view's header names a one-to-one chat: who its messages without an author are from
        // (the bar of what plays says so).
        let title: Option<SharedString> =
            view.elements
                .iter()
                .find_map(|element| match &element.kind {
                    ElementKind::Header(spec) => Some(spec.title.clone().into()),
                    _ => None,
                });
        // Each tree's place among the view's trees: a board's column.
        let mut column = 0;
        let mut present = HashSet::new();
        let mut first_tree = None;
        for element in &mut view.elements {
            present.insert(element.id.clone());
            match &mut element.kind {
                ElementKind::TextField(spec) => self.sync_field(&element.id, spec, cx),
                ElementKind::Tree(spec) => {
                    // The rows move into the tree's state: the stored view stays light.
                    let spec = std::mem::replace(
                        spec,
                        TreeSpec {
                            rows: Vec::new(),
                            empty_text: spec.empty_text.clone(),
                            cards: spec.cards,
                            two_line: spec.two_line,
                        },
                    );
                    let filled = self.trees.contains_key(&element.id);
                    let tree = self
                        .trees
                        .entry(element.id.clone())
                        .or_insert_with(TreeState::new);
                    let came = if arrivals && filled {
                        let moves = spec.cards.then_some((&columns, column));
                        came_in(&tree.rows, &spec.rows, moves)
                    } else {
                        Vec::new()
                    };
                    tree.update(spec);
                    tree.arrive(came, now);
                    tree.column = column;
                    column += 1;
                    first_tree.get_or_insert_with(|| element.id.clone());
                }
                ElementKind::Markdown(source) => self.sync_markdown(&element.id, source, cx),
                ElementKind::Conversation(spec) => {
                    self.sync_conversation(&element.id, spec, title.clone(), cx)
                }
                ElementKind::Gallery(spec) => self.sync_gallery(&element.id, spec, cx),
                _ => {}
            }
        }
        // What the user flipped, the plugin now says.
        self.toggled.clear();
        self.element_bounds.borrow_mut().retain(|id, _| {
            present.contains(id)
                || id
                    .split_once('/')
                    .is_some_and(|(list, _)| present.contains(list))
        });
        self.fields.retain(|id, _| present.contains(id));
        if self.chrome == Chrome::Dialog {
            let came = self.fields.keys().any(|id| !fields_before.contains(id));
            let lost = self
                .focused_field
                .as_ref()
                .is_some_and(|id| !self.fields.contains_key(id));
            if lost || (came && self.focused_field.is_none()) {
                self.refocus = true;
            }
        }
        self.trees.retain(|id, _| present.contains(id));
        self.markdown.retain(|id, _| present.contains(id));
        self.conversations.retain(|id, _| present.contains(id));
        self.conversation_fields
            .retain(|id, _| present.contains(id));
        self.galleries.retain(|id, _| present.contains(id));
        if !self
            .active_tree
            .as_ref()
            .is_some_and(|id| self.trees.contains_key(id))
        {
            self.active_tree = first_tree;
        }
        self.holds_tree = holds_tree(&view.elements);
        self.holds_cards = holds_cards(&view.elements);
        self.view = Some(view);
        cx.notify();
    }

    /// Each card's column (its tree's place among the view's trees), as the last view had it.
    fn card_columns(&self) -> HashMap<String, usize> {
        self.trees
            .values()
            .filter(|tree| tree.cards)
            .flat_map(|tree| tree.rows.iter().map(|row| (row.key.clone(), tree.column)))
            .collect()
    }

    /// How far the screen has faded in after the plugin switched to it (1 in place), asking for
    /// the next frame while it does.
    fn screen_shown(&mut self, window: &Window) -> f32 {
        let Some(since) = self.screen_since else {
            return 1.;
        };
        let shown = motion::animate(since, motion::FADE, window);
        if shown >= 1. {
            self.screen_since = None;
        }
        shown
    }

    /// Shown in the island or hidden.
    /// Drawn now: the island's window shown, the tab the active one.
    pub fn is_visible(&self) -> bool {
        self.visible
    }

    pub fn set_visible(&mut self, visible: bool, cx: &mut Context<Self>) {
        self.visible = visible;
        // A conversation tells the plugin what is seen only while it is in sight (API 0.5).
        for (conversation, _) in self.conversations.values() {
            conversation.update(cx, |conversation, cx| conversation.set_shown(visible, cx));
        }
        cx.notify();
    }

    pub fn contains_focus(&self, window: &Window, cx: &App) -> bool {
        self.focus_handle.contains_focused(window, cx)
    }

    fn emit(&self, element: &str, event: UiEvent, cx: &mut Context<Self>) {
        cx.emit(PluginViewEvent::Input(UiInput {
            window: self.window.to_string(),
            element: element.to_string(),
            event,
        }));
    }

    // --- Fields ---

    fn sync_field(&mut self, id: &str, spec: &TextFieldSpec, cx: &mut Context<Self>) {
        // A field that became multi-line (or single-line), or a password (or plain), is made
        // anew.
        if self.fields.get(id).is_some_and(|field| {
            field.input.multiline() != spec.multiline || field.secret != spec.secret
        }) {
            self.fields.remove(id);
        }
        if let Some(field) = self.fields.get_mut(id) {
            if field.plugin_text != spec.text {
                field.plugin_text = spec.text.clone();
                field.echo = Some(spec.text.clone());
                field.input.set_text(&spec.text, cx);
            }
            return;
        }
        let placeholder: SharedString = spec.placeholder.clone().unwrap_or_default().into();
        let element = id.to_string();
        let (input, subscription) = if spec.multiline {
            let input = cx.new(|cx| PromptInput::new(placeholder, cx).max_rows(MAX_FIELD_ROWS));
            input.update(cx, |input, cx| input.set_text(&spec.text, cx));
            let subscription = cx.subscribe(&input, move |this, input, event, cx| {
                if matches!(event, PromptInputEvent::Changed) {
                    let text = input.read(cx).text();
                    this.field_changed(&element, text, cx);
                }
            });
            (FieldInput::Lines(input), subscription)
        } else {
            let (code, secret) = (spec.code, spec.secret);
            let input = cx.new(|cx| {
                let input = TextInput::new(placeholder, cx);
                let input = if code { input.code() } else { input };
                if secret { input.masked() } else { input }
            });
            input.update(cx, |input, cx| input.set_text(&spec.text, cx));
            let subscription = cx.subscribe(&input, move |this, input, _: &InputEvent, cx| {
                let text = input.read(cx).text();
                this.field_changed(&element, text, cx);
            });
            (FieldInput::Line(input), subscription)
        };
        self.fields.insert(
            id.to_string(),
            Field {
                input,
                secret: spec.secret,
                plugin_text: spec.text.clone(),
                echo: Some(spec.text.clone()),
                _subscription: subscription,
            },
        );
    }

    /// The text of a field changed: the plugin hears it, unless the view itself put it there.
    fn field_changed(&mut self, element: &str, text: String, cx: &mut Context<Self>) {
        let Some(field) = self.fields.get_mut(element) else {
            return;
        };
        if field.echo.take().is_some_and(|echo| echo == text) {
            return;
        }
        self.emit(element, UiEvent::Changed(text), cx);
    }

    fn submit_field(&mut self, id: &str, cx: &mut Context<Self>) {
        if let Some(field) = self.fields.get(id) {
            let text = field.input.text(cx);
            self.emit(id, UiEvent::Submitted(text), cx);
        }
    }

    /// ⇥ (⇧⇥ — `forward` false): the next (previous) text field of the view, in the order of
    /// the elements, takes the keyboard; from outside the fields — the first (the last).
    pub fn focus_field_step(&mut self, forward: bool, window: &mut Window, cx: &mut Context<Self>) {
        let order = self.field_order(cx);
        if order.is_empty() {
            return;
        }
        let current = order
            .iter()
            .position(|handle| handle.contains_focused(window, cx));
        let next = match (current, forward) {
            (Some(index), true) => (index + 1) % order.len(),
            (Some(index), false) => (index + order.len() - 1) % order.len(),
            (None, true) => 0,
            (None, false) => order.len() - 1,
        };
        window.focus(&order[next]);
        cx.notify();
    }

    /// The text fields' focus handles in the order of the view's elements.
    fn field_order(&self, cx: &App) -> Vec<FocusHandle> {
        let Some(view) = &self.view else {
            return Vec::new();
        };
        view.elements
            .iter()
            .filter_map(|element| self.fields.get(&element.id))
            .map(|field| field.input.focus_handle(cx))
            .collect()
    }

    /// The view's first text field takes the keyboard (a dialog that opens, API 0.5); false when
    /// the view has none.
    pub fn focus_first_field(&self, window: &mut Window, cx: &App) -> bool {
        match self.field_order(cx).first() {
            Some(handle) => {
                window.focus(handle);
                true
            }
            None => false,
        }
    }

    /// Whether the plugin has given the view its content.
    pub fn has_view(&self) -> bool {
        self.view.is_some()
    }

    /// The view's content keeps its own height (a dialog, a Settings block — API 0.5) rather
    /// than taking the height it is given.
    fn natural_height(&self) -> bool {
        match self.chrome {
            Chrome::Settings => true,
            Chrome::Dialog => !self.holds_gallery,
            _ => false,
        }
    }

    /// A dialog of this view is as tall as it may be: its gallery takes the height left (a
    /// profile's media).
    pub fn fills_dialog(&self) -> bool {
        self.chrome == Chrome::Dialog && self.holds_gallery
    }

    /// The inset of text, fields and buttons from the content's edge: none in a Settings block,
    /// which lines up with the page's headings.
    fn content_inset(&self) -> f32 {
        match self.chrome {
            Chrome::Settings => 0.,
            _ => CONTENT_INSET,
        }
    }

    /// The inset of a tree's rows from the content's edge.
    fn row_inset(&self) -> f32 {
        match self.chrome {
            Chrome::Settings => 0.,
            _ => ROW_INSET,
        }
    }

    /// The height of a tree's row as this window draws it: a two-line row of a Settings block is
    /// a card with a gap under it.
    fn tree_row_height(&self, tree: &TreeState) -> f32 {
        if self.chrome == Chrome::Settings && tree.two_line && !tree.cards {
            // The row's own 2 px gap gives way to the cards' gap.
            TWO_LINE_HEIGHT - 2. + SETTINGS_ROW_GAP
        } else {
            tree.row_height()
        }
    }

    /// ↵ in a multi-line field: a line break at the caret.
    fn new_line(&mut self, id: &str, cx: &mut Context<Self>) {
        if let Some(Field {
            input: FieldInput::Lines(input),
            ..
        }) = self.fields.get(id)
        {
            input.update(cx, |input, cx| input.insert("\n", cx));
        }
    }

    // --- Markdown ---

    fn sync_markdown(&mut self, id: &str, source: &str, cx: &mut Context<Self>) {
        if self
            .markdown
            .get(id)
            .is_some_and(|markdown| markdown.source == source)
        {
            return;
        }
        // Drawn at once as plain Markdown; code blocks get their colors in the background.
        let blocks = markdown::parse(source);
        let scopes = markdown::scopes(cx);
        let (element, text) = (id.to_string(), source.to_string());
        let mut highlighted = blocks.clone();
        let highlight = cx.spawn(async move |this, cx| {
            let blocks = cx
                .background_executor()
                .spawn(async move {
                    markdown::highlight(&mut highlighted, None, &scopes);
                    highlighted
                })
                .await;
            this.update(cx, |this, cx| {
                if let Some(markdown) = this.markdown.get_mut(&element)
                    && markdown.source == text
                {
                    markdown.blocks = blocks;
                    cx.notify();
                }
            })
            .ok();
        });
        self.markdown.insert(
            id.to_string(),
            Markdown {
                source: source.to_string(),
                blocks,
                _highlight: highlight,
            },
        );
    }

    /// A `conversation` element of the view: made the first time, its spec (and the view's
    /// header's title) passed on later.
    fn sync_conversation(
        &mut self,
        id: &str,
        spec: &ConversationSpec,
        title: Option<SharedString>,
        cx: &mut Context<Self>,
    ) {
        if let Some((conversation, _)) = self.conversations.get(id) {
            conversation.update(cx, |conversation, cx| {
                conversation.set_spec(spec, cx);
                conversation.set_title(title);
            });
            return;
        }
        let plugin = self.plugin.clone();
        let conversation = cx.new(|cx| {
            let mut conversation = Conversation::new(plugin, spec.clone(), cx);
            conversation.set_title(title);
            conversation
        });
        self.conversation_fields
            .insert(id.to_string(), conversation.read(cx).field_bounds());
        let element = id.to_string();
        let subscription = cx.subscribe(
            &conversation,
            move |this, _, event: &ConversationEvent, cx| match event {
                ConversationEvent::Ui(event) => this.emit(&element, event.clone(), cx),
            },
        );
        self.conversations
            .insert(id.to_string(), (conversation, subscription));
    }

    /// A `gallery` element of the view (API 0.5): made the first time, its spec passed on later.
    fn sync_gallery(&mut self, id: &str, spec: &GallerySpec, cx: &mut Context<Self>) {
        let natural = self.natural_height();
        if let Some((gallery, _)) = self.galleries.get(id) {
            gallery.update(cx, |gallery, cx| gallery.set_spec(spec, natural, cx));
            return;
        }
        let plugin = self.plugin.clone();
        let gallery = cx.new(|_| Gallery::new(plugin, spec.clone(), natural));
        let element = id.to_string();
        let subscription =
            cx.subscribe(
                &gallery,
                move |this, _, event: &GalleryEvent, cx| match event {
                    GalleryEvent::Ui(event) => this.emit(&element, event.clone(), cx),
                },
            );
        self.galleries
            .insert(id.to_string(), (gallery, subscription));
    }

    /// ⌘F, ⌘G, ⇧⌘G (API 0.5): to the plugin, from the window's root.
    fn find(&mut self, event: UiEvent, cx: &mut Context<Self>) {
        let root = self
            .view
            .as_ref()
            .and_then(|view| view.elements.first())
            .map(|element| element.id.clone())
            .unwrap_or_default();
        self.emit(&root, event, cx);
    }

    // --- Trees ---

    fn active_tree_mut(&mut self) -> Option<(String, &mut TreeState)> {
        let id = self.active_tree.clone()?;
        let tree = self.trees.get_mut(&id)?;
        Some((id, tree))
    }

    /// Moves the selection of the active tree; down, the row ends up at the bottom edge, up, at
    /// the top one.
    fn move_selection(
        &mut self,
        to: impl FnOnce(Option<usize>, usize) -> usize,
        cx: &mut Context<Self>,
    ) {
        let Some((id, tree)) = self.active_tree_mut() else {
            return;
        };
        if tree.visible.is_empty() {
            return;
        }
        let current = tree.selected_index();
        let index = to(current, tree.visible.len()).min(tree.visible.len() - 1);
        let strategy = match current {
            Some(current) if index < current => ScrollStrategy::Top,
            _ => ScrollStrategy::Bottom,
        };
        let selected = tree.select(index);
        tree.scroll.scroll_to_item(index, strategy);
        if let Some(key) = selected {
            self.emit(&id, UiEvent::Selected(key), cx);
        }
        cx.notify();
    }

    fn page_rows(&self) -> usize {
        let Some(tree) = self.active_tree.as_ref().and_then(|id| self.trees.get(id)) else {
            return DEFAULT_PAGE_ROWS;
        };
        let height = f32::from(tree.scroll.0.borrow().base_handle.bounds().size.height);
        if height <= 0. {
            return DEFAULT_PAGE_ROWS;
        }
        ((height / tree.row_height()) as usize)
            .saturating_sub(1)
            .max(1)
    }

    fn expand(&mut self, _: &Expand, _: &mut Window, cx: &mut Context<Self>) {
        let Some((id, tree)) = self.active_tree_mut() else {
            return;
        };
        match tree.expand_selected() {
            TreeMove::Toggled(key, expanded) => {
                tree.user_toggled(key.clone(), expanded);
                self.emit(&id, UiEvent::Expanded((key, expanded)), cx)
            }
            TreeMove::Selected(index, key) => {
                tree.scroll.scroll_to_item(index, ScrollStrategy::Bottom);
                self.emit(&id, UiEvent::Selected(key), cx)
            }
            TreeMove::None => return,
        }
        cx.notify();
    }

    fn collapse(&mut self, _: &Collapse, _: &mut Window, cx: &mut Context<Self>) {
        let Some((id, tree)) = self.active_tree_mut() else {
            return;
        };
        match tree.collapse_selected() {
            TreeMove::Toggled(key, expanded) => {
                tree.user_toggled(key.clone(), expanded);
                self.emit(&id, UiEvent::Expanded((key, expanded)), cx)
            }
            TreeMove::Selected(index, key) => {
                tree.scroll.scroll_to_item(index, ScrollStrategy::Top);
                self.emit(&id, UiEvent::Selected(key), cx)
            }
            TreeMove::None => return,
        }
        cx.notify();
    }

    fn activate(&mut self, _: &Activate, _: &mut Window, cx: &mut Context<Self>) {
        let Some((id, tree)) = self.active_tree_mut() else {
            return;
        };
        if let Some(key) = tree.selected.clone() {
            self.click_opened = None;
            self.emit(&id, UiEvent::Activated(key), cx);
        }
    }

    /// ⌘↵: the first primary button of the selected row — a card's "Take to Work" — as if pressed.
    fn run_row_action(&mut self, _: &RunRowAction, _: &mut Window, cx: &mut Context<Self>) {
        let Some((id, tree)) = self.active_tree_mut() else {
            return;
        };
        let Some(key) = tree.selected.clone() else {
            return;
        };
        let action = tree
            .rows
            .iter()
            .find(|row| row.key == key)
            .and_then(|row| row.actions.iter().find(|action| action.primary))
            .map(|action| action.id.clone());
        if let Some(action) = action {
            self.emit(&id, UiEvent::RowAction((key, action)), cx);
        }
    }

    /// A click on a row: selects it; a row without children opens with the first click, a row
    /// with children expands or collapses with a double click.
    fn click_row(
        &mut self,
        tree_id: &str,
        index: usize,
        click_count: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        window.focus(&self.focus_handle);
        self.active_tree = Some(tree_id.to_string());
        let Some(tree) = self.trees.get_mut(tree_id) else {
            return;
        };
        let Some(visible) = tree.visible.get(index).copied() else {
            return;
        };
        let key = tree.rows[visible.row].key.clone();
        let selected = tree.select(index);
        let toggled = (click_count >= 2 && visible.has_children).then(|| {
            let expanded = tree.toggle(visible.row);
            tree.user_toggled(key.clone(), expanded);
            expanded
        });
        if let Some(key) = selected {
            self.emit(tree_id, UiEvent::Selected(key), cx);
        }
        if let Some(expanded) = toggled {
            self.emit(tree_id, UiEvent::Expanded((key, expanded)), cx);
        } else if click_count == 1 && !visible.has_children {
            self.click_opened = Some(Instant::now());
            self.emit(tree_id, UiEvent::Activated(key), cx);
        }
        cx.notify();
    }

    /// The chevron: expands or collapses the row, without selecting it.
    fn click_chevron(
        &mut self,
        tree_id: &str,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        window.focus(&self.focus_handle);
        self.active_tree = Some(tree_id.to_string());
        let Some(tree) = self.trees.get_mut(tree_id) else {
            return;
        };
        let Some(visible) = tree.visible.get(index).copied() else {
            return;
        };
        let key = tree.rows[visible.row].key.clone();
        let expanded = tree.toggle(visible.row);
        tree.user_toggled(key.clone(), expanded);
        self.emit(tree_id, UiEvent::Expanded((key, expanded)), cx);
        cx.notify();
    }

    fn render_tree_rows(
        &mut self,
        tree_id: &str,
        range: Range<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let ui = Theme::ui(cx);
        let focused =
            self.focus_handle.is_focused(window) && self.active_tree.as_deref() == Some(tree_id);
        if let Some(tree) = self.trees.get_mut(tree_id) {
            tree.settle();
        }
        let Some(tree) = self.trees.get(tree_id) else {
            return Vec::new();
        };
        // A card's line of tags has the list's width less the insets — as of the last frame;
        // before the first one every tag is drawn (and clipped).
        let list_width = f32::from(tree.scroll.0.borrow().base_handle.bounds().size.width);
        let look = RowsLook {
            height: tree.row_height(),
            actions: tree.has_actions,
            tags_width: (list_width > 0.)
                .then_some(list_width - 2. * (ROW_INSET + CARD_PADDING_X + 1.)),
        };
        range
            .filter_map(|index| {
                let visible = tree.visible.get(index).copied()?;
                let row = &tree.rows[visible.row];
                let selected = tree.selected.as_ref() == Some(&row.key);
                let expanded = visible.has_children && tree.is_expanded(visible.row);
                let mut motion = RowMotion {
                    chevron: tree.disclosure.chevron(&row.key, expanded, window),
                    unfold: tree.disclosure.unfold(index, window),
                    slide: None,
                };
                if let Some(arrival) = tree.arrivals.get(&row.key) {
                    let value = motion::animate(arrival.since, arrival.curve(), window);
                    if arrival.side == 0. {
                        motion.unfold = motion.unfold.min(value);
                    } else {
                        motion.slide = Some((arrival.side, value));
                    }
                }
                Some(if tree.cards {
                    self.render_tree_card(
                        tree_id, index, visible, row, selected, motion, focused, look, window, ui,
                        cx,
                    )
                } else if tree.two_line {
                    self.render_two_line_row(
                        tree_id, index, row, selected, motion, focused, window, ui, cx,
                    )
                } else {
                    self.render_tree_row(
                        tree_id, index, visible, row, selected, motion, focused, window, ui, cx,
                    )
                })
            })
            .collect()
    }

    /// Records where a row of a tree is drawn, as "<tree>/<row key>" (API 0.5): a picker the
    /// plugin opens for the row (from one of its buttons) stands under it.
    fn record_row(
        &self,
        tree_id: &str,
        key: &str,
    ) -> impl Fn(Vec<Bounds<Pixels>>, &mut Window, &mut App) + 'static {
        let (bounds, key) = (self.element_bounds.clone(), format!("{tree_id}/{key}"));
        move |children, _, _| {
            if let Some(row) = children.first() {
                bounds.borrow_mut().insert(key.clone(), *row);
            }
        }
    }

    /// A row's buttons (`tree-row.actions`): compact, the primary one in the accent. A press is
    /// `row-action`; it doesn't reach the row (no selection, no opening).
    fn render_row_actions(
        &self,
        tree_id: &str,
        row: &TreeRow,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        div()
            .flex_none()
            .flex()
            .items_center()
            .gap(px(ROW_ACTION_GAP))
            .children(row.actions.iter().enumerate().map(|(position, action)| {
                let id = ElementId::Name(
                    format!("plugin-row-action-{tree_id}-{}-{position}", row.key).into(),
                );
                let action_icon = action
                    .icon
                    .as_deref()
                    .and_then(|name| plugin_icon(&self.plugin, name, &ui));
                let label = action.label.as_deref().map(single_line);
                let button = match (label, action_icon) {
                    (Some(label), action_icon) if action.primary => ui::primary_button(
                        id, label, true, ui,
                    )
                    .when_some(action_icon, |button, action_icon| {
                        button
                            .pl(px(7.))
                            .gap_1()
                            .flex_row_reverse()
                            .justify_end()
                            .child(action_icon.render(ui.accent_text).size(px(13.)))
                    }),
                    (Some(label), Some(action_icon)) => text_button_with_icon(
                        id,
                        action_icon.render(ui.text_muted).size(px(13.)),
                        label,
                        ui,
                    ),
                    (Some(label), None) => ui::text_button(id, label, false, ui),
                    (None, Some(action_icon)) => {
                        ui::icon_button_plugin(id, &action_icon, ui).size(px(ROW_ACTION_HEIGHT))
                    }
                    (None, None) => {
                        ui::icon_button(id, IconName::More, ui).size(px(ROW_ACTION_HEIGHT))
                    }
                };
                // A labelled button is a notch smaller than a toolbar's: it sits on a card.
                let button = if action.label.is_some() {
                    button
                        .h(px(ROW_ACTION_HEIGHT))
                        .px(px(8.))
                        .text_size(px(theme::TEXT_SM))
                } else {
                    button
                };
                let button = match action.tooltip.as_deref() {
                    Some(tooltip) => button.tooltip(ui::tooltip(single_line(tooltip), None)),
                    None => button,
                };
                let tree = tree_id.to_string();
                let key = row.key.clone();
                let action = action.id.clone();
                button
                    // The press is the button's: the row under it neither selects nor opens.
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        cx.stop_propagation();
                        this.emit(&tree, UiEvent::RowAction((key.clone(), action.clone())), cx);
                    }))
            }))
    }

    #[allow(clippy::too_many_arguments)]
    fn render_tree_row(
        &self,
        tree_id: &str,
        index: usize,
        visible: Visible,
        row: &TreeRow,
        selected: bool,
        motion: RowMotion,
        focused: bool,
        window: &mut Window,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let row_icon = row
            .icon
            .as_deref()
            .and_then(|name| plugin_icon(&self.plugin, name, &ui));
        let avatar = row.avatar.as_ref().map(|avatar| {
            crate::plugins::conversation::render_avatar(
                avatar,
                ROW_AVATAR,
                &self.plugin,
                cx.entity_id(),
                window,
                cx,
            )
        });
        let chevron = {
            let tree = tree_id.to_string();
            div()
                .flex_none()
                .w(px(CHEVRON_WIDTH))
                .h_full()
                .flex()
                .items_center()
                .justify_center()
                .when(visible.has_children, |chevron| {
                    chevron.on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _: &MouseDownEvent, window, cx| {
                            cx.stop_propagation();
                            this.click_chevron(&tree, index, window, cx)
                        }),
                    )
                })
                .children(
                    visible
                        .has_children
                        .then(|| icons::chevron(motion.chevron, ui.dim).size(px(CHEVRON_SIZE))),
                )
        };
        // The id lets the hover's backdrop fade.
        let body = div()
            .id("plugin-tree-body")
            .relative()
            .size_full()
            .overflow_hidden()
            .flex()
            .items_center()
            .pr_2()
            .rounded(px(RADIUS_SM))
            .child(indent_guides(visible.depth, ui))
            .child(chevron)
            .map(|body| match avatar {
                Some(avatar) => body.child(avatar.ml(px(ICON_GAP))),
                None => body.children(
                    row_icon.map(|row_icon| row_icon.render(ui.text_muted).ml(px(ICON_GAP))),
                ),
            })
            .child(
                div()
                    .ml(px(LABEL_GAP))
                    .min_w(px(LABEL_MIN_WIDTH))
                    .flex_shrink()
                    .truncate()
                    .flex()
                    .gap(px(LABEL_GAP))
                    .child(styled(&row.label, ui, selected, true))
                    .children(
                        row.subtitle
                            .as_ref()
                            .map(|subtitle| styled(subtitle, ui, selected, true)),
                    ),
            )
            // Tags after the label, whole: the first few, then "+N"; the label truncates first.
            .when(!row.tags.is_empty(), |body| {
                let hidden = row.tags.len().saturating_sub(LIST_TAGS);
                body.child(
                    div()
                        .ml(px(LABEL_GAP))
                        .flex_none()
                        .flex()
                        .items_center()
                        .gap(px(TAG_GAP))
                        .children(
                            row.tags
                                .iter()
                                .take(LIST_TAGS)
                                .map(|tag| tag_badge(tag, ui)),
                        )
                        .when(hidden > 0, |tags| {
                            tags.child(ui::badge(format!("+{hidden}"), ui.text_muted))
                        }),
                )
            })
            // In a narrow row the detail gives way first (a line number keeps its width when there
            // is room), then the label; never wider than half of the row.
            .children(row.detail.clone().map(|detail| {
                let mut detail = div()
                    .ml(px(LABEL_GAP))
                    .min_w_0()
                    .max_w(relative(0.5))
                    .truncate()
                    .text_size(px(theme::TEXT_SM))
                    .text_color(if selected { ui.text_muted } else { ui.dim })
                    .child(single_line(&detail));
                detail.style().flex_shrink = Some(DETAIL_SHRINK);
                detail
            }))
            .child(div().flex_1().min_w(px(LABEL_GAP)))
            .when(row.mention, |body| {
                body.child(mention_mark(MENTION_SMALL, ui).mr(px(4.)))
            })
            .children(row.badge.clone().map(|badge| {
                ui::badge(
                    single_line(&badge),
                    match row.badge_tone {
                        Some(Tone::Accent) => ui.accent_text,
                        _ => ui.text_muted,
                    },
                )
            }))
            // The row's buttons: at its end while it is selected; while it is only hovered, over
            // its end — so they take no room from the label in the other rows. They fade in under
            // the pointer (an id keeps the fade).
            .when(!row.actions.is_empty(), |body| {
                let actions = self.render_row_actions(tree_id, row, ui, cx);
                if selected {
                    body.child(div().ml(px(LABEL_GAP)).child(actions))
                } else {
                    body.child(
                        div()
                            .id("plugin-row-actions")
                            .absolute()
                            .top_0()
                            .bottom_0()
                            .right_0()
                            .flex()
                            .items_center()
                            .opacity(0.)
                            .group_hover(ROW_GROUP, |style| style.opacity(1.))
                            .child(
                                div()
                                    .h_full()
                                    .pl_1()
                                    .pr_1()
                                    .flex()
                                    .items_center()
                                    .rounded_r(px(RADIUS_SM))
                                    .bg(ui.island)
                                    .child(actions),
                            ),
                    )
                }
            });
        let body = if selected {
            selection_colors(body, &row.key, focused, false, ui).into_any_element()
        } else {
            body.group_hover(ROW_GROUP, move |style| style.bg(ui.hover))
                .into_any_element()
        };
        let tree = tree_id.to_string();
        let element = div()
            .on_children_prepainted(self.record_row(tree_id, &row.key))
            .id(("plugin-tree-row", index))
            .group(ROW_GROUP)
            .h(px(ROW_HEIGHT))
            .w_full()
            .px(px(ROW_INSET))
            .whitespace_nowrap()
            .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                this.click_row(&tree, index, event.click_count(), window, cx)
            }))
            .child(body);
        motion.style(element).into_any_element()
    }

    /// A row of two lines (API 0.5, a list of chats): the avatar (or the icon) on the left; the
    /// label, its icons and the detail (a time) on the first line; the subtitle (the last message)
    /// and the badge on the second — the accent one for unread, the muted one for a muted chat.
    #[allow(clippy::too_many_arguments)]
    fn render_two_line_row(
        &self,
        tree_id: &str,
        index: usize,
        row: &TreeRow,
        selected: bool,
        motion: RowMotion,
        focused: bool,
        window: &mut Window,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let picture = match &row.avatar {
            Some(avatar) => crate::plugins::conversation::render_avatar(
                avatar,
                TWO_LINE_AVATAR,
                &self.plugin,
                cx.entity_id(),
                window,
                cx,
            ),
            None => div()
                .flex_none()
                .size(px(TWO_LINE_AVATAR))
                .flex()
                .items_center()
                .justify_center()
                .children(
                    row.icon
                        .as_deref()
                        .and_then(|name| plugin_icon(&self.plugin, name, &ui))
                        .map(|glyph| glyph.render(ui.text_muted)),
                ),
        };
        let label_icons = row.label_icons.iter().filter_map(|name| {
            plugin_icon(&self.plugin, name, &ui).map(|glyph| {
                let color = if let Some(desc) = crate::base::agent_registry::descriptor(name, cx) {
                    crate::base::icons::agent_brand_color(&desc, ui)
                } else {
                    match name.as_str() {
                        "claude" => ui.claude,
                        "agents" => ui.accent_text,
                        _ => ui.dim,
                    }
                };
                glyph.render(color).size(px(12.))
            })
        });
        let badge = row.badge.clone().map(|badge| {
            let (background, color) = match row.badge_tone {
                Some(Tone::Accent) => (ui.accent, ui.on_accent),
                Some(Tone::Muted) => (UiColors::tint(ui.foreground, 0.12), ui.text_muted),
                _ => (UiColors::tint(ui.text_muted, 0.16), ui.text_muted),
            };
            div()
                .flex_none()
                .min_w(px(18.))
                .h(px(18.))
                .px(px(5.))
                .rounded(px(9.))
                .bg(background)
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(theme::TEXT_XS))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(color)
                .child(single_line(&badge))
        });
        let body = div()
            .id("plugin-tree-body")
            .size_full()
            .flex()
            .items_center()
            .gap(px(11.))
            .px(px(10.))
            .rounded(px(9.))
            .child(picture)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(3.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .child(
                                div()
                                    .min_w_0()
                                    .truncate()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(styled(&row.label, ui, selected, true)),
                            )
                            .children(label_icons)
                            // Tags after the name (API 0.5): a member's roles.
                            .children(row.tags.iter().map(|tag| tag_badge(tag, ui).flex_none()))
                            .child(div().flex_1())
                            .children(row.detail.clone().map(|detail| {
                                div()
                                    .flex_none()
                                    .text_size(px(theme::TEXT_XS))
                                    .text_color(ui.dim)
                                    .child(single_line(&detail))
                            })),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .text_size(px(12.5))
                                    .text_color(ui.text_muted)
                                    .children(
                                        row.subtitle
                                            .as_ref()
                                            .map(|subtitle| styled(subtitle, ui, selected, true)),
                                    ),
                            )
                            // A mention as the messengers mark it: "@" next to the unread count.
                            .when(row.mention, |line| {
                                line.child(mention_mark(MENTION_SIZE, ui))
                            })
                            .children(badge),
                    ),
            );
        // A Settings block's row is a card (an account) with its buttons always there; elsewhere
        // the buttons show at the row's end while it is selected or hovered, as a list row's.
        let card = self.chrome == Chrome::Settings;
        let body = body
            .when(card, |body| {
                body.px(px(12.))
                    .rounded(px(ui::RADIUS_MD))
                    .border_1()
                    .border_color(ui.island_border)
            })
            .when(!row.actions.is_empty(), |body| {
                let actions = self.render_row_actions(tree_id, row, ui, cx);
                if card {
                    return body.child(actions);
                }
                // Over the row's end on the row's own color, the text fading under them: a
                // chat's buttons take no room from its title (a list of chats has several).
                let tint = match (selected, focused) {
                    (true, true) => ui.list_selected,
                    (true, false) => ui.list_selected_inactive,
                    (false, _) => ui.hover,
                };
                let color = ui.island.blend(tint);
                body.relative().child(
                    div()
                        .id("plugin-row-actions")
                        .absolute()
                        .top_0()
                        .bottom_0()
                        .right_0()
                        .flex()
                        .when(!selected, |overlay| {
                            overlay
                                .opacity(0.)
                                .group_hover(ROW_GROUP, |style| style.opacity(1.))
                        })
                        .child(
                            div()
                                .w(px(ROW_ACTIONS_FADE))
                                .h_full()
                                .bg(gpui::linear_gradient(
                                    90.,
                                    gpui::linear_color_stop(UiColors::tint(color, 0.), 0.),
                                    gpui::linear_color_stop(color, 1.),
                                )),
                        )
                        .child(
                            div()
                                .h_full()
                                .pr(px(10.))
                                .flex()
                                .items_center()
                                .rounded_r(px(9.))
                                .bg(color)
                                .child(actions),
                        ),
                )
            });
        let body = if selected {
            selection_colors(body, &row.key, focused, false, ui).into_any_element()
        } else {
            body.group_hover(ROW_GROUP, move |style| style.bg(ui.hover))
                .into_any_element()
        };
        let tree = tree_id.to_string();
        let gap = if card { SETTINGS_ROW_GAP } else { 2. };
        let element = div()
            .on_children_prepainted(self.record_row(tree_id, &row.key))
            .id(("plugin-tree-row", index))
            .group(ROW_GROUP)
            .h(px(TWO_LINE_HEIGHT - 2. + gap))
            .w_full()
            .px(px(self.row_inset()))
            .pb(px(gap))
            .whitespace_nowrap()
            .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                this.click_row(&tree, index, event.click_count(), window, cx)
            }))
            .child(body);
        motion.style(element).into_any_element()
    }

    /// A row of a tree of cards (a board's column): the icon, the label and the badge, the
    /// subtitle under them (two lines at most), the detail — on a card of a fixed height, with a gap
    /// under it. Selection, hover and clicks are those of a list row.
    #[allow(clippy::too_many_arguments)]
    fn render_tree_card(
        &self,
        tree_id: &str,
        index: usize,
        visible: Visible,
        row: &TreeRow,
        selected: bool,
        motion: RowMotion,
        focused: bool,
        look: RowsLook,
        window: &mut Window,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let row_icon = row
            .icon
            .as_deref()
            .and_then(|name| plugin_icon(&self.plugin, name, &ui));
        let chevron = visible.has_children.then(|| {
            let tree = tree_id.to_string();
            div()
                .flex_none()
                .w(px(CHEVRON_WIDTH))
                .flex()
                .items_center()
                .justify_center()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _: &MouseDownEvent, window, cx| {
                        cx.stop_propagation();
                        this.click_chevron(&tree, index, window, cx)
                    }),
                )
                .child(icons::chevron(motion.chevron, ui.dim).size(px(CHEVRON_SIZE)))
        });
        let first_line = div()
            .flex_none()
            .h(px(CARD_LINE_HEIGHT))
            .flex()
            .items_center()
            .gap(px(LABEL_GAP))
            .whitespace_nowrap()
            .children(chevron)
            .children(row_icon.map(|row_icon| row_icon.render(ui.text_muted)))
            .child(
                div()
                    .min_w_0()
                    .flex_shrink()
                    .truncate()
                    .child(styled(&row.label, ui, selected, true)),
            )
            .child(div().flex_1())
            .when(row.mention, |line| {
                line.child(mention_mark(MENTION_SMALL, ui).mr(px(4.)))
            })
            .children(
                row.badge
                    .clone()
                    .map(|badge| ui::badge(single_line(&badge), ui.text_muted)),
            );
        // The id lets the hover's backdrop fade.
        let card = div()
            .id("plugin-tree-card")
            .size_full()
            .overflow_hidden()
            .flex()
            .flex_col()
            .px(px(CARD_PADDING_X))
            .py(px(CARD_PADDING_Y))
            .rounded(px(ui::RADIUS_MD))
            .border_1()
            .text_size(px(TEXT_SIZE))
            .child(first_line)
            // Two lines of the subtitle at most. No … on the second: gpui 0.2.2 panics truncating
            // a clamped multi-line text inside a multi-byte character (Cyrillic).
            .children(row.subtitle.as_ref().map(|subtitle| {
                div()
                    .flex_none()
                    .mt(px(4.))
                    .min_w_0()
                    .max_h(px(CARD_SUBTITLE_LINE * 2.))
                    .overflow_hidden()
                    .line_height(px(CARD_SUBTITLE_LINE))
                    .line_clamp(2)
                    .text_color(ui.foreground)
                    .child(styled(subtitle, ui, selected, false))
            }))
            // One line of tags: the ones that fit, then "+N" for the rest.
            .when(!row.tags.is_empty(), |card| {
                let shown = fitting_tags(&row.tags, look.tags_width, window);
                let hidden = row.tags.len() - shown;
                card.child(
                    div()
                        .flex_none()
                        .mt(px(CARD_TAGS_GAP))
                        .h(px(CARD_TAGS_LINE))
                        .flex()
                        .items_center()
                        .gap(px(TAG_GAP))
                        .overflow_hidden()
                        .children(row.tags[..shown].iter().map(|tag| tag_badge(tag, ui)))
                        .when(hidden > 0, |line| {
                            line.child(ui::badge(format!("+{hidden}"), ui.text_muted))
                        }),
                )
            })
            .child(div().flex_1().min_h(px(6.)))
            // The foot: the detail, and the row's buttons on the right.
            .when(row.detail.is_some() || !row.actions.is_empty(), |card| {
                card.child(
                    div()
                        .flex_none()
                        .h(px(if look.actions {
                            ROW_ACTION_HEIGHT
                        } else {
                            CARD_DETAIL_LINE
                        }))
                        .flex()
                        .items_center()
                        .gap(px(LABEL_GAP))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .line_height(px(CARD_DETAIL_LINE))
                                .truncate()
                                .text_size(px(theme::TEXT_SM))
                                .text_color(if selected { ui.text_muted } else { ui.dim })
                                .children(row.detail.as_deref().map(single_line)),
                        )
                        .when(!row.actions.is_empty(), |foot| {
                            foot.child(self.render_row_actions(tree_id, row, ui, cx))
                        }),
                )
            });
        let card = if selected {
            selection_colors(card, &row.key, focused, true, ui).into_any_element()
        } else {
            card.bg(ui.elevated)
                .border_color(ui.elevated_border)
                .group_hover(ROW_GROUP, move |style| style.bg(ui.hover))
                .into_any_element()
        };
        let tree = tree_id.to_string();
        let element = div()
            .on_children_prepainted(self.record_row(tree_id, &row.key))
            .id(("plugin-tree-row", index))
            .group(ROW_GROUP)
            .h(px(look.height))
            .w_full()
            .px(px(ROW_INSET))
            .pb(px(CARD_GAP))
            .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                this.click_row(&tree, index, event.click_count(), window, cx)
            }))
            .child(card);
        motion.style(element).into_any_element()
    }

    // --- Toggles and buttons ---

    fn flip(&mut self, id: &str, on: bool, cx: &mut Context<Self>) {
        self.toggled.insert(id.to_string(), on);
        self.emit(id, UiEvent::Toggled(on), cx);
        cx.notify();
    }

    // --- Drawing ---

    fn render_header(&self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let ui = Theme::ui(cx);
        div()
            .flex_none()
            .h(px(HEADER_HEIGHT))
            .pl(px(CONTENT_INSET))
            .pr(px(ROW_INSET))
            .flex()
            .items_center()
            .gap_0p5()
            .child(
                ui::section_label(self.title.clone(), ui)
                    .flex_1()
                    .min_w_0()
                    .truncate(),
            )
            // The left island's tools have no Hide in their headers: their icons and ⇧Esc hide
            // them.
            .when(self.chrome != Chrome::Left, |header| {
                header.child(
                    ui::icon_button("plugin-view-hide", IconName::ChevronRight, ui)
                        .tooltip(ui::tooltip(
                            tr("Hide"),
                            ui::shortcut_in(&Hide, &self.focus_handle, window, cx),
                        ))
                        .on_click(|_, window, cx| window.dispatch_action(Box::new(Hide), cx)),
                )
            })
    }

    /// The view's content: the root and what it holds, `shown` of the way faded in
    /// ([`PluginView::screen_shown`]).
    fn render_content(
        &self,
        shown: f32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let ui = Theme::ui(cx);
        let Some(view) = &self.view else {
            // A Settings block waits for its plugin without a word: the page has its own.
            return match self.chrome {
                Chrome::Settings => div().into_any_element(),
                _ => empty_state(tr("Nothing to show"), ui).into_any_element(),
            };
        };
        if view.elements.is_empty() {
            return match self.chrome {
                Chrome::Settings => div().into_any_element(),
                _ => empty_state(tr("Nothing to show"), ui).into_any_element(),
            };
        }
        let mut drawn = HashSet::new();
        let root = self.render_element(&view.elements, 0, Parent::Root, 0, &mut drawn, window, cx);
        match self.chrome {
            // The page scrolls: the block is as tall as its content.
            Chrome::Settings => {
                return div()
                    .w_full()
                    .flex()
                    .flex_col()
                    .when(shown < 1., |content| content.opacity(shown))
                    .child(root)
                    .into_any_element();
            }
            // A gallery takes the height the dialog has left and scrolls by itself.
            Chrome::Dialog if self.holds_gallery => {
                return div()
                    .size_full()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .pb_3()
                    .when(shown < 1., |content| content.opacity(shown))
                    .child(root)
                    .into_any_element();
            }
            // As tall as the content until the dialog stops growing, then it scrolls.
            Chrome::Dialog => {
                return div()
                    .id("plugin-view-content")
                    .w_full()
                    .min_h_0()
                    .flex_shrink()
                    .flex()
                    .flex_col()
                    .overflow_y_scroll()
                    .track_scroll(&self.scroll)
                    .pb_5()
                    .when(shown < 1., |content| content.opacity(shown))
                    .child(root)
                    .into_any_element();
            }
            Chrome::Island | Chrome::Tab | Chrome::Left => {}
        }
        if self.holds_tree.first().copied().unwrap_or(false) {
            // A tree scrolls by itself and takes the height left. What comes under it (a button
            // at the foot: FluxGram's Add Chat) keeps the island's bottom gap; a tree at the very
            // end has its own.
            let tree_last = view
                .elements
                .first()
                .and_then(|root| root.children.last())
                .and_then(|last| view.elements.get(*last as usize))
                .is_some_and(|last| {
                    matches!(
                        last.kind,
                        ElementKind::Tree(_)
                            | ElementKind::Conversation(_)
                            | ElementKind::Gallery(_)
                    )
                });
            div()
                .size_full()
                .flex()
                .flex_col()
                .pt_1()
                .when(!tree_last, |content| content.pb_3())
                .when(shown < 1., |content| content.opacity(shown))
                .child(root)
                .into_any_element()
        } else {
            div()
                .id("plugin-view-content")
                .size_full()
                .flex()
                .flex_col()
                .overflow_y_scroll()
                .track_scroll(&self.scroll)
                .pt_1()
                .pb_3()
                .when(shown < 1., |content| content.opacity(shown))
                .child(root)
                .into_any_element()
        }
    }

    /// An element and its children. Each element is drawn once and no deeper than
    /// [`MAX_DEPTH`]: a view with a cycle in it stays harmless.
    #[allow(clippy::too_many_arguments)]
    fn render_element(
        &self,
        elements: &[Element],
        index: usize,
        parent: Parent,
        depth: usize,
        drawn: &mut HashSet<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let ui = Theme::ui(cx);
        let Some(element) = elements.get(index) else {
            return div().into_any_element();
        };
        if depth > MAX_DEPTH || !drawn.insert(index) {
            return div().into_any_element();
        }
        // A dialog and a Settings block keep their content's height: nothing in them takes the
        // height left.
        let natural = self.natural_height();
        let holds_tree = !natural && self.holds_tree.get(index).copied().unwrap_or(false);
        let mut children =
            |window: &mut Window, cx: &mut Context<Self>, parent: Parent| -> Vec<AnyElement> {
                element
                    .children
                    .iter()
                    .map(|&child| {
                        self.render_element(
                            elements,
                            child as usize,
                            parent,
                            depth + 1,
                            drawn,
                            window,
                            cx,
                        )
                    })
                    .collect()
            };
        let id = element.id.as_str();
        let drawn_element = match &element.kind {
            // A column of cards in a row is a board's lane: a tinted surface under its heading and
            // cards, as the columns of Tracker's board.
            ElementKind::Column
                if parent == Parent::Row
                    && self.holds_cards.get(index).copied().unwrap_or(false) =>
            {
                div()
                    .w_full()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .gap(px(LANE_PADDING))
                    .pt(px(LANE_PADDING + 2.))
                    .rounded(px(ui::RADIUS_LG))
                    .bg(UiColors::tint(ui.foreground, 0.035))
                    .children(children(window, cx, Parent::Column))
                    .into_any_element()
            }
            ElementKind::Column => div()
                .w_full()
                .flex()
                .flex_col()
                .gap(px(BLOCK_GAP))
                .when(holds_tree, |column| column.flex_1().min_h_0())
                .children(children(window, cx, Parent::Column))
                .into_any_element(),
            // A row of trees (a board's columns, each a heading and a tree) takes the height left,
            // and its children stretch down it: each tree scrolls by itself.
            // A row of columns of cards (a board) keeps each column readable and scrolls sideways
            // when the tab is too narrow for all of them — by a sideways swipe or Shift+wheel: a
            // scroll down over the board goes to its lanes.
            ElementKind::Row if self.holds_cards.get(index).copied().unwrap_or(false) => div()
                .id(SharedString::from(format!("plugin-row-{id}")))
                .w_full()
                .min_w_0()
                .flex_1()
                .min_h_0()
                .flex()
                .gap(px(ROW_GAP + 2.))
                .px(px(ROW_INSET))
                .pb(px(ROW_INSET))
                .overflow_x_scroll()
                .map(own_axis_only)
                .children(children(window, cx, Parent::Row))
                .into_any_element(),
            ElementKind::Row => div()
                .w_full()
                .min_w_0()
                .flex()
                .gap(px(ROW_GAP))
                // Without an alignment a flex row stretches its children (taffy's default).
                .map(|row| match holds_tree {
                    true => row.flex_1().min_h_0(),
                    // Buttons that don't fit go on the next line rather than off the edge.
                    false => row.items_center().flex_wrap().gap_y(px(ROW_LINE_GAP)),
                })
                .children(children(window, cx, Parent::Row))
                .into_any_element(),
            ElementKind::Toolbar => div()
                .flex_none()
                .w_full()
                .h(px(TOOLBAR_HEIGHT))
                .px(px(ROW_INSET))
                .flex()
                .items_center()
                .gap(px(TOOLBAR_GAP))
                .children(children(window, cx, Parent::Row))
                .into_any_element(),
            ElementKind::Text(spans) => div()
                .min_w_0()
                .text_size(px(TEXT_SIZE))
                .when(parent == Parent::Row, |text| text.truncate())
                .child(styled(spans, ui, false, parent == Parent::Row))
                .into_any_element(),
            ElementKind::Markdown(_) => match self.markdown.get(id) {
                Some(markdown) => div()
                    .min_w_0()
                    .text_size(px(TEXT_SIZE))
                    .child(markdown::render(
                        &markdown.blocks,
                        ui.foreground,
                        Theme::get(cx),
                    ))
                    .into_any_element(),
                None => div().into_any_element(),
            },
            ElementKind::Button(spec) => self.render_button(id, spec, cx),
            ElementKind::TextField(_) => match self.fields.get(id).map(|field| &field.input) {
                Some(FieldInput::Line(input)) => {
                    let element = id.to_string();
                    // In a row, as the project search query: the field takes the row's width.
                    let cancelled = element.clone();
                    div()
                        .key_context(FIELD_CONTEXT)
                        .w_full()
                        .flex()
                        .items_center()
                        .on_action(cx.listener(move |this, _: &SubmitField, _, cx| {
                            this.submit_field(&element, cx)
                        }))
                        .on_action(cx.listener(move |this, _: &CancelField, _, cx| {
                            this.cancel_field(&cancelled, cx)
                        }))
                        .child(div().flex_1().min_w_0().flex().child(input.clone()))
                        .into_any_element()
                }
                Some(FieldInput::Lines(input)) => self.render_lines(id, input, cx),
                None => div().into_any_element(),
            },
            ElementKind::Toggle(spec) => self.render_toggle(id, spec, parent, cx),
            ElementKind::Tree(spec) => self.render_tree(id, spec, cx),
            ElementKind::Divider => match parent {
                Parent::Row => div()
                    .flex_none()
                    .w(px(1.))
                    .h(px(16.))
                    .mx_1()
                    .bg(ui.divider)
                    .into_any_element(),
                _ => ui::divider(ui)
                    .mx(px(GAP))
                    .my(px(DIVIDER_MARGIN))
                    .into_any_element(),
            },
            ElementKind::Spacer => div().flex_1().into_any_element(),
            ElementKind::Progress(fraction) => div()
                .w_full()
                .flex()
                .flex_col()
                .child(progress_bar(
                    match fraction {
                        Some(done) => Progress::Fraction(*done),
                        None => Progress::Indeterminate,
                    },
                    ui,
                ))
                .into_any_element(),
            ElementKind::Badge(spec) => self.render_badge(id, spec, cx),
            ElementKind::Properties(properties) => self.render_properties(id, properties, cx),
            ElementKind::Image(spec) => self.render_image(id, spec, window, cx),
            ElementKind::Avatar(spec) => div()
                .flex()
                .child(crate::plugins::conversation::render_avatar(
                    spec,
                    HEADER_AVATAR,
                    &self.plugin,
                    cx.entity_id(),
                    window,
                    cx,
                ))
                .into_any_element(),
            ElementKind::Qr(text) => div()
                .w_full()
                .flex()
                .justify_center()
                .child(crate::plugins::qr::render(text))
                .into_any_element(),
            ElementKind::Header(spec) => self.render_header_element(id, spec, window, cx),
            ElementKind::Gallery(_) => match self.galleries.get(id) {
                Some((gallery, _)) => div()
                    .w_full()
                    .flex()
                    .flex_col()
                    .when(!natural, |block| block.flex_1().min_h_0())
                    .child(gallery.clone())
                    .into_any_element(),
                None => div().into_any_element(),
            },
            ElementKind::Conversation(_) => match self.conversations.get(id) {
                Some((conversation, _)) => div()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .flex()
                    .flex_col()
                    .child(conversation.clone())
                    .into_any_element(),
                None => div().into_any_element(),
            },
        };
        // In a column, text, fields and buttons line up with the title; a tree, a toolbar, a
        // divider span the island as in the file tree.
        let inset = parent != Parent::Row
            && matches!(
                element.kind,
                ElementKind::Text(_)
                    | ElementKind::Markdown(_)
                    | ElementKind::Button(_)
                    | ElementKind::TextField(_)
                    | ElementKind::Toggle(_)
                    | ElementKind::Progress(_)
                    | ElementKind::Badge(_)
                    | ElementKind::Row
            );
        let grows = matches!(element.kind, ElementKind::Spacer)
            || (!natural
                && matches!(
                    element.kind,
                    ElementKind::Tree(_) | ElementKind::Conversation(_) | ElementKind::Gallery(_)
                ))
            || (matches!(element.kind, ElementKind::Column | ElementKind::Row) && holds_tree);
        let block = div().when(inset, |block| block.px(px(self.content_inset())));
        let block = if parent == Parent::Row {
            match element.kind {
                // Trees side by side share the row's width and take its whole height; a column of
                // cards keeps a readable width.
                _ if grows && holds_tree => {
                    let cards = self.holds_cards.get(index).copied().unwrap_or(false);
                    block
                        .flex_1()
                        .map(|block| match cards {
                            true => block.min_w(px(CARD_COLUMN_MIN_WIDTH)),
                            false => block.min_w_0(),
                        })
                        .min_h_0()
                        .flex()
                        .flex_col()
                }
                // A field takes the room left in a row; text gives way and truncates.
                _ if grows => block.flex_1(),
                ElementKind::TextField(_) => block.flex_1().min_w_0().flex().flex_col(),
                // A column of text in a row (a chat's header: the title over the subtitle) takes
                // the room left, its lines truncating, rather than none; so does a header.
                ElementKind::Column | ElementKind::Header(_) => {
                    block.flex_1().min_w_0().flex().flex_col()
                }
                ElementKind::Text(_) | ElementKind::Markdown(_) => block.min_w_0().flex_shrink(),
                _ => block.flex_none(),
            }
        } else {
            // A flex column: the element stretches across (percentages inside a plain block
            // resolve to nothing); buttons and checkboxes keep their own width.
            let keeps_width = matches!(
                &element.kind,
                ElementKind::Button(_)
                    | ElementKind::Badge(_)
                    | ElementKind::Toggle(ToggleSpec {
                        style: ToggleStyle::Checkbox,
                        ..
                    })
            );
            let block = block
                .w_full()
                .flex()
                .flex_col()
                .when(keeps_width, |block| block.items_start());
            if grows {
                block.flex_1().min_h_0()
            } else {
                block.flex_none()
            }
        };
        // Where the element was drawn: a plugin's picker opens under it (part 10.3).
        let bounds = self.element_bounds.clone();
        let element_id = element.id.clone();
        block
            .on_children_prepainted(move |children, _, _| {
                if let Some(drawn) = children.first() {
                    bounds.borrow_mut().insert(element_id.clone(), *drawn);
                }
            })
            .child(drawn_element)
            .into_any_element()
    }

    /// A picture (API 0.5): as wide as the column lets it, up to its own size; a click is
    /// `clicked`.
    fn render_image(
        &self,
        id: &str,
        spec: &ImageSpec,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let column = self
            .content_bounds
            .get()
            .map(|bounds| f32::from(bounds.size.width) - 2. * CONTENT_INSET)
            .filter(|width| *width > 0.)
            .unwrap_or(self.width.get() - 2. * CONTENT_INSET);
        let (width, height) = match (spec.width, spec.height) {
            (0, _) | (_, 0) => (column.min(240.), column.min(240.) * 0.75),
            (width, height) => {
                let scale = (column / width as f32).min(1.);
                (width as f32 * scale, height as f32 * scale)
            }
        };
        let picture = crate::plugins::conversation::render_picture(
            spec,
            (width.max(1.), height.max(1.)),
            &self.plugin,
            cx.entity_id(),
            window,
            cx,
        );
        let element = id.to_string();
        div()
            .id(SharedString::from(format!("plugin-image-{id}")))
            .flex_none()
            .cursor_pointer()
            .child(picture)
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.emit(&element, UiEvent::Clicked, cx)
            }))
            .into_any_element()
    }

    /// A header (API 0.5): the avatar, the title and the line under it — a chat's over its feed;
    /// `large`, a profile's top: the large avatar over the centered title and line. The whole of
    /// it is a button (`clicked`), lit while the mouse is over it.
    fn render_header_element(
        &self,
        id: &str,
        spec: &HeaderSpec,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let ui = Theme::ui(cx);
        let avatar = spec.avatar.as_ref().map(|avatar| {
            crate::plugins::conversation::render_avatar(
                avatar,
                if spec.large {
                    PROFILE_AVATAR
                } else {
                    HEADER_ELEMENT_AVATAR
                },
                &self.plugin,
                cx.entity_id(),
                window,
                cx,
            )
        });
        let title = div()
            .min_w_0()
            .max_w_full()
            .truncate()
            .font_weight(FontWeight::SEMIBOLD)
            .text_size(px(if spec.large {
                theme::TEXT_LG
            } else {
                theme::TEXT_MD
            }))
            .text_color(ui.foreground)
            .child(single_line(&spec.title));
        let subtitle = (!spec.subtitle.is_empty()).then(|| {
            div()
                .min_w_0()
                .max_w_full()
                .truncate()
                .text_size(px(theme::TEXT_SM))
                .text_color(ui.text_muted)
                .child(styled(&spec.subtitle, ui, false, true))
        });
        let element = id.to_string();
        let header = div()
            .id(ElementId::Name(format!("plugin-header-{id}").into()))
            .w_full()
            .min_w_0()
            .rounded(px(ui::RADIUS_MD))
            .cursor_pointer()
            .hover(move |style| style.bg(ui.hover))
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.emit(&element, UiEvent::Clicked, cx)
            }));
        match spec.large {
            true => header
                .flex()
                .flex_col()
                .items_center()
                .gap(px(4.))
                .px(px(12.))
                .pt(px(12.))
                .pb(px(10.))
                .children(avatar.map(|avatar| avatar.mb(px(6.))))
                .child(title)
                .children(subtitle)
                .into_any_element(),
            false => header
                .flex()
                .items_center()
                .gap(px(10.))
                .px(px(6.))
                .py(px(4.))
                .children(avatar)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(px(1.))
                        .child(title)
                        .children(subtitle),
                )
                .into_any_element(),
        }
    }

    /// The labels' column of every properties list (API 0.3) — the longest label as the UI font
    /// draws it, within [`PROPERTY_LABEL_SHARE`] of the content's width (the island's before the
    /// first frame) — and every label and value cut to its column with "…".
    fn measure_properties(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.label_widths.clear();
        self.property_texts.clear();
        let Some(view) = &self.view else {
            return;
        };
        let width = self
            .content_bounds
            .get()
            .map(|area| f32::from(area.size.width))
            .unwrap_or(self.width.get());
        // The list's rows are inset from the content's edges, and their text from the rows'.
        let room = width - 2. * CONTENT_INSET;
        let font = window.text_style().font();
        let mut wrapper = cx.text_system().line_wrapper(font.clone(), px(TEXT_SIZE));
        let measure = |text: &str| {
            let run = TextRun {
                len: text.len(),
                font: font.clone(),
                color: gpui::black(),
                background_color: None,
                underline: None,
                strikethrough: None,
            };
            let text: SharedString = text.to_string().into();
            let shaped = window
                .text_system()
                .shape_line(text, px(TEXT_SIZE), &[run], None);
            f32::from(shaped.width)
        };
        for element in &view.elements {
            let ElementKind::Properties(properties) = &element.kind else {
                continue;
            };
            let labels: Vec<String> = properties
                .iter()
                .map(|property| single_line(&property.label))
                .collect();
            let widths: Vec<f32> = labels.iter().map(|label| measure(label)).collect();
            let column = label_column_width(&widths, room);
            self.label_widths.insert(element.id.clone(), column);
            for ((property, label), label_width) in properties.iter().zip(labels).zip(widths) {
                let label = if label_width > column {
                    cut_to(&mut wrapper, &font, &label, column)
                } else {
                    label
                };
                let chevron = if property.editable {
                    CHEVRON_SIZE + 4.
                } else {
                    0.
                };
                let value_room = room - column - PROPERTY_COLUMN_GAP - chevron;
                let value = cut_spans(&mut wrapper, &font, &property.value, value_room);
                self.property_texts
                    .insert(format!("{}/{}", element.id, property.id), (label, value));
            }
        }
    }

    /// A properties list (API 0.3): the labels in one dim column, the values beside them — an
    /// editable one with a chevron, the whole row answering the mouse; a click is
    /// `activated(property)`. Each value's bounds are kept as "<list>/<property>" for a picker
    /// opened under it.
    fn render_properties(
        &self,
        id: &str,
        properties: &[Property],
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let ui = Theme::ui(cx);
        let label_width = self
            .label_widths
            .get(id)
            .copied()
            .unwrap_or(PROPERTY_LABEL_MIN_WIDTH);
        let rows = properties.iter().map(|property| {
            let (label, spans) = self
                .property_texts
                .get(&format!("{id}/{}", property.id))
                .cloned()
                .unwrap_or_else(|| (single_line(&property.label), property.value.clone()));
            let value = if spans.iter().all(|span| span.text.trim().is_empty()) {
                div().text_color(ui.dim).child("—").into_any_element()
            } else {
                // One line, cut with "…" by `measure_properties`, as a properties panel's: a value
                // cut by `line_clamp` breaks off mid-word, and gpui 0.2.2 panics on Cyrillic when the
                // clamp gets an ellipsis.
                div()
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .child(styled(&spans, ui, false, true))
                    .into_any_element()
            };
            // Where the value was drawn: a picker the plugin opens for this property stands under
            // it ("<list>/<property>").
            let (bounds, key) = (self.element_bounds.clone(), format!("{id}/{}", property.id));
            let row = div()
                .on_children_prepainted(move |cells, _, _| {
                    if let Some(value) = cells.get(1) {
                        bounds.borrow_mut().insert(key.clone(), *value);
                    }
                })
                .id(ElementId::Name(
                    format!("plugin-property-{id}-{}", property.id).into(),
                ))
                .w_full()
                .min_h(px(PROPERTY_ROW_HEIGHT))
                .px(px(CONTENT_INSET - ROW_INSET))
                .py(px(PROPERTY_PADDING_Y))
                .flex()
                .items_start()
                .gap(px(PROPERTY_COLUMN_GAP))
                .rounded(px(RADIUS_SM))
                .line_height(px(PROPERTY_ROW_HEIGHT - 2. * PROPERTY_PADDING_Y))
                .child(
                    div()
                        .flex_none()
                        .w(px(label_width))
                        .min_w_0()
                        .text_color(ui.text_muted)
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .child(label),
                )
                // The value takes the rest of the row and wraps there; an editable one's chevron
                // stands at the row's end, as a dropdown field's.
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .items_start()
                        .gap_1()
                        .child(div().flex_1().min_w_0().child(value))
                        .when(property.editable, |value| {
                            value.child(
                                div()
                                    .flex_none()
                                    .h(px(PROPERTY_ROW_HEIGHT - 2. * PROPERTY_PADDING_Y))
                                    .flex()
                                    .items_center()
                                    .child(
                                        icon(IconName::ChevronDown, ui.text_muted)
                                            .size(px(CHEVRON_SIZE)),
                                    ),
                            )
                        }),
                );
            if !property.editable {
                return row.into_any_element();
            }
            let (list, key) = (id.to_string(), property.id.clone());
            row.cursor_pointer()
                .hover(move |style| style.bg(ui.hover))
                .active(move |style| style.bg(ui.pressed))
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.emit(&list, UiEvent::Activated(key.clone()), cx)
                }))
                .into_any_element()
        });
        div()
            .w_full()
            .px(px(ROW_INSET))
            .flex()
            .flex_col()
            .gap(px(PROPERTY_ROW_GAP))
            .text_size(px(TEXT_SIZE))
            .children(rows)
            .into_any_element()
    }

    /// A multi-line field (API 0.3): a box like a text field's around the growing input; its focus
    /// ring comes in and fades out as a text field's does ([`ui::focus_field`]).
    fn render_lines(
        &self,
        id: &str,
        input: &Entity<PromptInput>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let ui = Theme::ui(cx);
        let focused = self.focused_field.as_deref() == Some(id);
        let (submit, line) = (id.to_string(), id.to_string());
        let focus = input.focus_handle(cx);
        let field = div()
            .id(ElementId::Name(format!("plugin-lines-{id}").into()))
            .key_context(LINES_CONTEXT)
            .w_full()
            .px_2p5()
            .py(px(6.))
            .rounded(px(ui::RADIUS_MD))
            .bg(ui.input_background)
            .border_1()
            .when(!focused, |field| {
                field.hover(move |style| style.border_color(ui.elevated_border))
            })
            .cursor(CursorStyle::IBeam)
            // A click on the box's padding puts the caret into the field.
            .on_click(move |_, window, _| window.focus(&focus))
            .on_action(
                cx.listener(move |this, _: &SubmitField, _, cx| this.submit_field(&submit, cx)),
            )
            .on_action(cx.listener(move |this, _: &NewLine, _, cx| this.new_line(&line, cx)))
            .child(input.clone());
        let ring = ElementId::Name(format!("plugin-lines-focus-{id}").into());
        ui::focus_field(field, ring, focused, ui).into_any_element()
    }

    /// A badge (API 0.3): a colored label; with `menu` it is a dropdown — a button of a toolbar's
    /// height with the label and a chevron (a status with its transitions, the board to show),
    /// and a click is `clicked`.
    fn render_badge(&self, id: &str, spec: &BadgeSpec, cx: &mut Context<Self>) -> AnyElement {
        let ui = Theme::ui(cx);
        let neutral = matches!(spec.tone, Tone::Normal | Tone::Muted);
        let color = match spec.tone {
            // A neutral badge is muted, as the tree's badges.
            Tone::Normal | Tone::Muted => ui.text_muted,
            tone => tone_color(tone, ui),
        };
        if !spec.menu {
            return ui::badge(single_line(&spec.text), color).into_any_element();
        }
        // A neutral dropdown reads as a field's button; a toned one keeps its color as a chip.
        let (text_color, background, border, hover) = if neutral {
            (
                ui.foreground,
                ui.input_background,
                ui.input_border,
                ui.hover,
            )
        } else {
            (
                color,
                UiColors::tint(color, 0.14),
                UiColors::tint(color, 0.32),
                UiColors::tint(color, 0.22),
            )
        };
        let element = id.to_string();
        div()
            .id(ElementId::Name(format!("plugin-badge-{id}").into()))
            .flex_none()
            .max_w(px(320.))
            .h(px(ui::ICON_BUTTON_SIZE))
            .pl(px(10.))
            .pr(px(7.))
            .flex()
            .items_center()
            .gap(px(5.))
            .rounded(px(ui::RADIUS_SM))
            .border_1()
            .border_color(border)
            .bg(background)
            .text_size(px(theme::TEXT_SM))
            .font_weight(FontWeight::MEDIUM)
            .text_color(text_color)
            .cursor_pointer()
            .hover(move |style| style.bg(hover))
            .active(motion::press)
            .child(div().min_w_0().truncate().child(single_line(&spec.text)))
            .child(
                icon(
                    IconName::ChevronDown,
                    if neutral { ui.text_muted } else { color },
                )
                .size(px(12.)),
            )
            .on_click(cx.listener(move |this, _, _, cx| this.emit(&element, UiEvent::Clicked, cx)))
            .into_any_element()
    }

    fn render_button(&self, id: &str, spec: &ButtonSpec, cx: &mut Context<Self>) -> AnyElement {
        let ui = Theme::ui(cx);
        let element_id = ElementId::Name(format!("plugin-button-{id}").into());
        // At work after its press (API 0.5): the spinner in place of the icon, the label stays,
        // no press.
        if spec.busy {
            let label = spec.label.as_deref().map(|label| single_line(label).into());
            let button = ui::busy_button(element_id, label, spec.primary, ui);
            return match spec.tooltip.as_deref() {
                Some(tooltip) => button.tooltip(ui::tooltip(single_line(tooltip), None)),
                None => button,
            }
            .into_any_element();
        }
        let button_icon = spec
            .icon
            .as_deref()
            .and_then(|name| plugin_icon(&self.plugin, name, &ui));
        let label = spec.label.as_deref().map(single_line);
        let has_label = label.is_some();
        let button = match (label, button_icon) {
            // The accent button keeps its icon, before the label, as the other buttons do.
            (Some(label), Some(button_icon)) if spec.primary => match spec.badge.as_deref() {
                None => ui::primary_button(element_id, label, spec.enabled, ui)
                    .pl(px(8.))
                    .gap_1p5()
                    .flex_row_reverse()
                    .justify_end()
                    .child(button_icon.render(ui.accent_text).size(px(14.))),
                // With a count after the label: in order, the frame's own label left empty.
                Some(badge) => {
                    ui::primary_button(element_id, SharedString::default(), spec.enabled, ui)
                        .pl(px(8.))
                        .child(button_icon.render(ui.accent_text).size(px(14.)).mr(px(6.)))
                        .child(label)
                        .child(count_pill(badge, true, ui).ml(px(6.)))
                }
            },
            (Some(label), None) if spec.primary => {
                ui::primary_button(element_id, label, spec.enabled, ui)
            }
            (Some(label), Some(button_icon)) => text_button_with_icon(
                element_id,
                button_icon.render(ui.text_muted).size(px(14.)),
                label,
                ui,
            ),
            (Some(label), None) => ui::text_button(element_id, label, false, ui),
            (None, Some(button_icon)) => ui::icon_button_plugin(element_id, &button_icon, ui),
            (None, None) => ui::icon_button(element_id, IconName::More, ui),
        };
        // A count (API 0.5): a pill after the label; on an icon button, at its corner.
        let button = match spec.badge.as_deref() {
            Some(badge) if has_label && spec.primary => match spec.icon.is_some() {
                true => button,
                false => button.gap_1p5().child(count_pill(badge, true, ui)),
            },
            Some(badge) if has_label => button.gap_1p5().child(count_pill(badge, false, ui)),
            Some(badge) => button.relative().child(
                count_pill(badge, false, ui)
                    .absolute()
                    .top(px(-4.))
                    .right(px(-5.))
                    .min_w(px(14.))
                    .h(px(14.))
                    .px(px(3.))
                    .text_size(px(9.)),
            ),
            None => button,
        };
        let button = match spec.tooltip.as_deref() {
            Some(tooltip) => button.tooltip(ui::tooltip(single_line(tooltip), None)),
            None => button,
        };
        // Unavailable: dimmed, no hover or press; the change fades.
        let button = ui::available(button, spec.enabled);
        if !spec.enabled {
            return button.into_any_element();
        }
        let element = id.to_string();
        button
            .on_click(cx.listener(move |this, _, _, cx| this.emit(&element, UiEvent::Clicked, cx)))
            .into_any_element()
    }

    fn render_toggle(
        &self,
        id: &str,
        spec: &ToggleSpec,
        parent: Parent,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let ui = Theme::ui(cx);
        let on = self.toggled.get(id).copied().unwrap_or(spec.on);
        let element = id.to_string();
        let label = div()
            .min_w_0()
            .truncate()
            .text_size(px(TEXT_SIZE))
            .text_color(ui.foreground)
            .child(single_line(&spec.label));
        let row = div()
            .id(ElementId::Name(format!("plugin-toggle-{id}").into()))
            .min_w_0()
            .flex()
            .items_center()
            .gap_2()
            .cursor_pointer()
            .on_click(cx.listener(move |this, _, _, cx| this.flip(&element, !on, cx)));
        let id = ElementId::Name(format!("plugin-toggle-control-{id}").into());
        match spec.style {
            // A switch is a setting: the label on the left, the switch at the end of the line.
            ToggleStyle::Switch => row
                .when(parent != Parent::Row, |row| row.w_full())
                .child(label.flex_1())
                .child(ui::switch(id, on, ui)),
            ToggleStyle::Checkbox => row
                .child(ui::checkbox(id, CheckState::from_bool(on), ui))
                .child(label),
        }
        .into_any_element()
    }

    fn render_tree(&self, id: &str, spec: &TreeSpec, cx: &mut Context<Self>) -> AnyElement {
        let ui = Theme::ui(cx);
        let Some(tree) = self.trees.get(id) else {
            return div().into_any_element();
        };
        if tree.visible.is_empty() {
            let text = spec.empty_text.clone().unwrap_or_default();
            if spec.cards {
                // An empty board column says so where its cards would start.
                return div()
                    .w_full()
                    .flex_1()
                    .px(px(ROW_INSET + CARD_PADDING_X))
                    .pt_1()
                    .text_size(px(theme::TEXT_SM))
                    .text_color(ui.dim)
                    .child(text)
                    .into_any_element();
            }
            return empty_state(text, ui).into_any_element();
        }
        let tree_id = id.to_string();
        let list = uniform_list(
            ElementId::Name(format!("plugin-tree-{id}").into()),
            tree.visible.len(),
            cx.processor(move |this, range: Range<usize>, window, cx| {
                this.render_tree_rows(&tree_id, range, window, cx)
            }),
        )
        .track_scroll(tree.scroll.clone())
        // A sideways swipe over a board's lane slides the board, not the lane down.
        .map(own_axis_only)
        .size_full();
        if self.natural_height() {
            // As tall as its rows: the dialog or the Settings page scrolls, not the tree.
            let rows = tree.visible.len() as f32 * self.tree_row_height(tree);
            return div()
                .flex_none()
                .w_full()
                .h(px(rows))
                .child(list)
                .into_any_element();
        }
        div()
            .flex_1()
            .min_h_0()
            .w_full()
            .pb_2()
            .child(list)
            .into_any_element()
    }
}

impl Focusable for PluginView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for PluginView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ui = Theme::ui(cx);
        // The handle was released anywhere: the drag is over and the highlight goes away.
        self.resizing &= cx.has_active_drag();
        self.focused_field = self
            .fields
            .iter()
            .find(|(_, field)| field.input.focus_handle(cx).is_focused(window))
            .map(|(id, _)| id.clone());
        self.measure_properties(window, cx);
        let shown = self.screen_shown(window);
        let content = self.render_content(shown, window, cx);
        // A dialog's next screen (a sign-in's next step): its first field takes the keyboard; when
        // the field that had it went and none came, the view does — the keys (Esc, ⇥) keep working.
        if self.refocus && self.visible {
            self.refocus = false;
            if !self.focus_first_field(window, cx) && window.focused(cx).is_none() {
                window.focus(&self.focus_handle);
            }
        }
        let frame = div()
            .key_context(CONTEXT)
            .track_focus(&self.focus_handle)
            .relative()
            .when(!self.natural_height(), |frame| frame.h_full())
            .flex()
            .flex_col();
        let frame = match self.chrome {
            Chrome::Island => frame.flex_none().w(px(self.width.get())),
            Chrome::Tab | Chrome::Left => frame.w_full().min_w_0(),
            Chrome::Dialog => frame.w_full().min_w_0().min_h_0().flex_shrink(),
            Chrome::Settings => frame.w_full().min_w_0(),
        };
        frame
            .font_family(theme::UI_FONT)
            .text_size(px(TEXT_SIZE))
            .text_color(ui.foreground)
            // A click anywhere activates the window, as in JetBrains IDEs (the header's buttons then
            // dispatch through it). Before the children: a click into a field then focuses the
            // field itself.
            .capture_any_mouse_down(
                cx.listener(|this, _, window, _| window.focus(&this.focus_handle)),
            )
            .on_action(cx.listener(|this, _: &SelectNext, _, cx| {
                this.move_selection(|current, _| current.map_or(0, |i| i + 1), cx)
            }))
            .on_action(cx.listener(|this, _: &SelectPrevious, _, cx| {
                this.move_selection(|current, _| current.map_or(0, |i| i.saturating_sub(1)), cx)
            }))
            .on_action(
                cx.listener(|this, _: &SelectFirst, _, cx| this.move_selection(|_, _| 0, cx)),
            )
            .on_action(
                cx.listener(|this, _: &SelectLast, _, cx| {
                    this.move_selection(|_, len| len - 1, cx)
                }),
            )
            .on_action(cx.listener(|this, _: &SelectNextPage, _, cx| {
                let page = this.page_rows();
                this.move_selection(|current, _| current.map_or(0, |i| i + page), cx)
            }))
            .on_action(cx.listener(|this, _: &SelectPreviousPage, _, cx| {
                let page = this.page_rows();
                this.move_selection(
                    |current, _| current.map_or(0, |i| i.saturating_sub(page)),
                    cx,
                )
            }))
            .on_action(cx.listener(Self::expand))
            .on_action(cx.listener(Self::collapse))
            .on_action(cx.listener(Self::activate))
            .on_action(cx.listener(Self::run_row_action))
            .on_action(cx.listener(|this, _: &FocusNextField, window, cx| {
                this.focus_field_step(true, window, cx)
            }))
            // A tool window's or a tab's search is the plugin's (API 0.5); a dialog and a Settings
            // block leave the keys to Flux.
            .when(
                matches!(self.chrome, Chrome::Island | Chrome::Tab | Chrome::Left),
                |frame| {
                    frame
                        .on_action(
                            cx.listener(|this, _: &Find, _, cx| this.find(UiEvent::Find, cx)),
                        )
                        .on_action(
                            cx.listener(|this, _: &FindNext, _, cx| {
                                this.find(UiEvent::FindNext, cx)
                            }),
                        )
                        .on_action(cx.listener(|this, _: &FindPrevious, _, cx| {
                            this.find(UiEvent::FindPrevious, cx)
                        }))
                },
            )
            .on_action(cx.listener(|this, _: &FocusPreviousField, window, cx| {
                this.focus_field_step(false, window, cx)
            }))
            .map(|frame| match self.chrome {
                Chrome::Island => frame
                    .on_drag_move(
                        cx.listener(|this, event: &DragMoveEvent<DraggedEdge>, _, cx| {
                            // The handle sits in the gap to the left of the edge.
                            let width = f32::from(event.bounds.right() - event.event.position.x)
                                - ui::resize_handle_center(ui::style(cx));
                            this.width.set(width);
                            this.resizing = true;
                            cx.notify();
                        }),
                    )
                    .child(self.render_header(window, cx))
                    .child(ui::divider(ui).mx(px(GAP)))
                    .child(
                        div()
                            .flex_1()
                            .min_h_0()
                            .flex()
                            .flex_col()
                            .on_children_prepainted(record_area(&self.content_bounds))
                            .child(content),
                    )
                    .child(resize_handle(
                        self.resizing,
                        ui::resize_handle_center(ui::style(cx)),
                        ui,
                    )),
                // The left island: its header, like the tree's; the island's edge isn't dragged
                // here (the tree's and the commit window's are).
                Chrome::Left => frame
                    .child(self.render_header(window, cx))
                    .child(ui::divider(ui).mx(px(GAP)))
                    .child(
                        div()
                            .flex_1()
                            .min_h_0()
                            .flex()
                            .flex_col()
                            .on_children_prepainted(record_area(&self.content_bounds))
                            .child(content),
                    ),
                // A dialog: its frame has the title; the content lines up with it.
                Chrome::Dialog => frame.child(
                    div()
                        .w_full()
                        .min_h_0()
                        .flex_shrink()
                        .px(px(DIALOG_PADDING))
                        .flex()
                        .flex_col()
                        .on_children_prepainted(record_area(&self.content_bounds))
                        .child(content),
                ),
                // A Settings block: the page heads it and scrolls it.
                Chrome::Settings => frame.child(
                    div()
                        .w_full()
                        .flex()
                        .flex_col()
                        .on_children_prepainted(record_area(&self.content_bounds))
                        .child(content),
                ),
                // A tab: the editor's island frames it, the tab names it.
                Chrome::Tab => frame.child(
                    div()
                        .flex_1()
                        .min_h_0()
                        .pt(px(TAB_PADDING))
                        .px(px(TAB_PADDING))
                        .flex()
                        .flex_col()
                        .on_children_prepainted(record_area(&self.content_bounds))
                        .child(content),
                ),
            })
    }
}
