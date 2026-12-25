use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::time::{Duration, Instant};

use flux_plugin::api::events::{UiEvent, UiInput};
use flux_plugin::api::ui::{ConversationSpec, Element, ElementKind, GallerySpec, Look, View};

use gpui::prelude::*;
use gpui::{
    App, Bounds, Context, DragMoveEvent, Entity, EventEmitter, FocusHandle, Focusable, IntoElement,
    Pixels, Render, ScrollHandle, ScrollStrategy, SharedString, Window, div, px,
};

use crate::base::components::{self as ui, GAP};
use crate::base::theme::{self, Theme};
use crate::base::{markdown, motion};
use crate::conversation::{Conversation, ConversationEvent};
use crate::gallery::{Gallery, GalleryEvent};
use crate::model::view::{
    DEFAULT_PAGE_ROWS, TWO_LINE_HEIGHT, TreeMove, TreeState, another_screen, card_columns,
    header_toolbar, holds_cards, holds_tree, in_sight, on_scrolled_page, over_landscape, page_rows,
    sync_tree,
};
use crate::ui::view::{
    Activate, CONTENT_INSET, CONTEXT, Chrome, Collapse, DraggedEdge, Expand, Find, FindNext,
    FindPrevious, FocusNextField, FocusPreviousField, Markdown, PART_INSET, PluginView,
    PluginViewEvent, ROW_INSET, RunRowAction, SETTINGS_ROW_GAP, SelectFirst, SelectLast,
    SelectNext, SelectNextPage, SelectPrevious, SelectPreviousPage, TEXT_SIZE, record_area,
    resize_handle,
};

/// A tab's content keeps this far from the editor island's edges.
const TAB_PADDING: f32 = GAP;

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
    pub fn conversations(&self) -> impl Iterator<Item = &Entity<Conversation>> {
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
            styles: HashMap::new(),
            header: None,
            segments: HashMap::new(),
            shortcuts: None,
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
            on_page: Vec::new(),
            in_setup: Vec::new(),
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
    /// window over the app, a Settings block or an older plugin's window, Flux's own Esc.
    pub(in crate::ui::view) fn cancel_field(&mut self, id: &str, cx: &mut Context<Self>) {
        // Over the app Esc first empties a search, then closes the window.
        if !self.chrome.hears_cancel() && self.clear_search(id, cx) {
            return;
        }
        if !self.hears_cancel || !self.chrome.hears_cancel() {
            cx.propagate();
            return;
        }
        self.emit(id, UiEvent::Cancelled, cx);
    }

    /// Where the element `element` was drawn last; none while the window is hidden, the element
    /// isn't in the view or is scrolled out of sight (part 10.3: a plugin's picker under it — the
    /// window's anchor then).
    ///
    /// A property of a `properties` list is named `<list>/<property>` (API 0.3), a row of a tree
    /// `<tree>/<row key>` (API 0.5): its row, or the list when the row hasn't been drawn yet (or
    /// is scrolled away).
    pub fn element_bounds(&self, element: &str) -> Option<Bounds<Pixels>> {
        if !self.visible {
            return None;
        }
        // A conversation's field (part 5) or the field's leading action.
        if let Some(field) = element
            .rsplit_once('/')
            .filter(|(_, part)| matches!(*part, "field" | "action"))
            .and_then(|(conversation, _)| self.conversation_fields.get(conversation))
            .map(|(field, action)| match element.ends_with("/action") {
                true if action.get().is_some() => action,
                _ => field,
            })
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
        if self.in_header(element) {
            return Some(bounds);
        }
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
    /// moved to another column slides in from its side (`Arrival`) — not at a tree's first rows,
    /// not while the user types into a field of the view (a filter: nothing on the path of input
    /// animates), not in a hidden window.
    pub fn set_view(&mut self, view: View, cx: &mut Context<Self>) {
        self.set_styled_view(view, Vec::new(), cx);
    }

    /// The elements of [`Self::set_view`] and [`Self::set_styled_view`].
    pub(in crate::ui::view) fn set_elements(&mut self, mut view: View, cx: &mut Context<Self>) {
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
            card_columns(&self.trees)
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
        self.place_parts(&view.elements);
        // Each tree's place among the view's trees: a board's column.
        let mut column = 0;
        let mut present = HashSet::new();
        let mut first_tree = None;
        for (index, element) in view.elements.iter_mut().enumerate() {
            let look = self.look(index);
            present.insert(element.id.clone());
            if look == Some(Look::Segments) {
                self.segments.entry(element.id.clone()).or_default();
            }
            match &mut element.kind {
                ElementKind::TextField(spec) => {
                    let look = look.or(self.in_setup(index).then_some(Look::Landscape));
                    self.sync_field(&element.id, spec, look, cx)
                }
                ElementKind::Tree(spec) => {
                    sync_tree(
                        &mut self.trees,
                        &element.id,
                        spec,
                        look,
                        arrivals,
                        &columns,
                        column,
                        now,
                    );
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
        self.refocus_changed_fields(&fields_before);
        self.trees.retain(|id, _| present.contains(id));
        self.markdown.retain(|id, _| present.contains(id));
        self.conversations.retain(|id, _| present.contains(id));
        self.conversation_fields
            .retain(|id, _| present.contains(id));
        self.galleries.retain(|id, _| present.contains(id));
        self.segments.retain(|id, _| present.contains(id));
        if !self
            .active_tree
            .as_ref()
            .is_some_and(|id| self.trees.contains_key(id))
        {
            self.active_tree = first_tree;
        }
        self.holds_tree = holds_tree(&view.elements, &self.styles);
        self.holds_cards = holds_cards(&view.elements);
        self.view = Some(view);
        cx.notify();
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

    pub(in crate::ui::view) fn emit(&self, element: &str, event: UiEvent, cx: &mut Context<Self>) {
        cx.emit(PluginViewEvent::Input(UiInput {
            window: self.window.to_string(),
            element: element.to_string(),
            event,
        }));
    }

    /// Whether the plugin has given the view its content.
    pub fn has_view(&self) -> bool {
        self.view.is_some()
    }

    /// A dialog whose fields changed puts the focus on one of them again.
    fn refocus_changed_fields(&mut self, before: &HashSet<String>) {
        if self.chrome != Chrome::Dialog {
            return;
        }
        let came = self.fields.keys().any(|id| !before.contains(id));
        let focused = self.focused_field.as_ref();
        let lost = focused.is_some_and(|id| !self.fields.contains_key(id));
        if lost || (came && self.focused_field.is_none()) {
            self.refocus = true;
        }
    }

    /// Which of the view's elements stand on a page, belong to a setup's step, go to the header.
    fn place_parts(&mut self, elements: &[Element]) {
        self.on_page = on_scrolled_page(elements, &self.styles);
        self.in_setup = over_landscape(elements, &self.styles);
        self.header = match self.chrome {
            Chrome::Tab | Chrome::Settings => None,
            _ => header_toolbar(elements, &self.styles),
        };
    }

    /// The view's content keeps its own height (a dialog, a Settings block — API 0.5) rather
    /// than taking the height it is given.
    pub(in crate::ui::view) fn natural_height(&self) -> bool {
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
    pub(in crate::ui::view) fn content_inset(&self) -> f32 {
        match self.chrome {
            Chrome::Settings => 0.,
            _ => CONTENT_INSET,
        }
    }

    /// The inset of a tree's rows from the content's edge.
    pub(in crate::ui::view) fn row_inset(&self) -> f32 {
        match self.chrome {
            Chrome::Settings => 0.,
            // The rows of a window's side line up with the search over them.
            Chrome::Window => PART_INSET,
            _ => ROW_INSET,
        }
    }

    /// The height of a tree's row as this window draws it: a two-line row of a Settings block is
    /// a card with a gap under it.
    pub(in crate::ui::view) fn tree_row_height(&self, tree: &TreeState) -> f32 {
        if self.chrome == Chrome::Settings && tree.two_line && !tree.cards {
            // The row's own 2 px gap gives way to the cards' gap.
            TWO_LINE_HEIGHT - 2. + SETTINGS_ROW_GAP
        } else {
            tree.row_height()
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
        let shown = conversation.read(cx);
        let places = (shown.field_bounds(), shown.action_bounds());
        self.conversation_fields.insert(id.to_string(), places);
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
        let index = to(current, tree.visible.len());
        // Over a heading, on to the next row that can be chosen.
        let forward = current.is_none_or(|current| index >= current);
        let Some(index) = tree.selectable(index, forward) else {
            return;
        };
        let strategy = match current {
            Some(current) if index < current => ScrollStrategy::Top,
            _ => ScrollStrategy::Bottom,
        };
        let selected = tree.select(index);
        tree.reveal(index, strategy);
        if let Some(key) = selected {
            self.emit(&id, UiEvent::Selected(key), cx);
        }
        cx.notify();
    }

    fn page_rows(&self) -> usize {
        let Some(tree) = self.active_tree.as_ref().and_then(|id| self.trees.get(id)) else {
            return DEFAULT_PAGE_ROWS;
        };
        let height = match tree.wrapped {
            true => tree.list.viewport_bounds().size.height,
            false => tree.scroll.0.borrow().base_handle.bounds().size.height,
        };
        let height = f32::from(height);
        page_rows(height, tree)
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
                tree.reveal(index, ScrollStrategy::Bottom);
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
                tree.reveal(index, ScrollStrategy::Top);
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
    /// with children expands or collapses with a double click — a file over its places with one.
    pub(in crate::ui::view) fn click_row(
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
        let folds = match tree.wrapped {
            true => click_count == 1,
            false => click_count >= 2,
        };
        let toggled = (folds && visible.has_children).then(|| {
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
    pub(in crate::ui::view) fn click_chevron(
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
        let padded = self.chrome == Chrome::Tab && !self.to_the_edges();
        let content = self.render_content(shown, window, cx);
        // A dialog, a large window and a tab have heads of their own.
        let header = matches!(self.chrome, Chrome::Island | Chrome::Left)
            .then(|| self.render_header(window, cx));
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
            Chrome::Tab | Chrome::Left | Chrome::Window => frame.w_full().min_w_0().min_h_0(),
            Chrome::Dialog => frame.w_full().min_w_0().min_h_0().flex_shrink(),
            Chrome::Settings => frame.w_full().min_w_0(),
        };
        frame
            .font_family(theme::ui_font())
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
            .when(self.chrome.has_search(), |frame| {
                frame
                    .on_action(cx.listener(|this, _: &Find, _, cx| this.find(UiEvent::Find, cx)))
                    .on_action(
                        cx.listener(|this, _: &FindNext, _, cx| this.find(UiEvent::FindNext, cx)),
                    )
                    .on_action(cx.listener(|this, _: &FindPrevious, _, cx| {
                        this.find(UiEvent::FindPrevious, cx)
                    }))
            })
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
                    .children(header)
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
                Chrome::Left => frame.children(header).child(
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
                // A tab: the editor's island frames it, the tab names it. A large window: its frame
                // has the header, the view goes to the edges.
                Chrome::Tab | Chrome::Window => frame.child(
                    div()
                        .flex_1()
                        .min_h_0()
                        .when(padded, |tab| tab.pt(px(TAB_PADDING)).px(px(TAB_PADDING)))
                        .flex()
                        .flex_col()
                        .on_children_prepainted(record_area(&self.content_bounds))
                        .child(content),
                ),
            })
    }
}
