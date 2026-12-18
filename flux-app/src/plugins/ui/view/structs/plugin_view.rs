use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Instant;

use flux_plugin::api::ui::{Span, View};
use gpui::{Bounds, Entity, FocusHandle, Pixels, ScrollHandle, SharedString, Subscription};

use crate::base::components as ui;
use crate::plugins::conversation::Conversation;
use crate::plugins::gallery::Gallery;
use crate::plugins::ui::view::{Chrome, Field, Markdown, TreeState};

pub struct PluginView {
    pub(in crate::plugins::ui::view) plugin: SharedString,
    pub(in crate::plugins::ui::view) window: SharedString,
    pub(in crate::plugins::ui::view) title: SharedString,
    pub(in crate::plugins::ui::view) chrome: Chrome,
    /// The plugin's last view; the rows of its trees live in [`Self::trees`].
    pub(in crate::plugins::ui::view) view: Option<View>,
    pub(in crate::plugins::ui::view) width: ui::RightIslandWidth,
    pub(in crate::plugins::ui::view) visible: bool,
    pub(in crate::plugins::ui::view) focus_handle: FocusHandle,
    /// The width handle is being dragged.
    pub(in crate::plugins::ui::view) resizing: bool,
    /// Text fields by element id.
    pub(in crate::plugins::ui::view) fields: HashMap<String, Field>,
    /// Trees by element id.
    pub(in crate::plugins::ui::view) trees: HashMap<String, TreeState>,
    /// The tree the keys work on: the first of the view, or the one clicked last.
    pub(in crate::plugins::ui::view) active_tree: Option<String>,
    /// Markdown by element id, parsed (code blocks highlighted in the background).
    pub(in crate::plugins::ui::view) markdown: HashMap<String, Markdown>,
    /// Conversations by element id (API 0.5): their messages come by `update_conversation`; each
    /// is a view of its own, its events passed on as the window's.
    pub(in crate::plugins::ui::view) conversations:
        HashMap<String, (Entity<Conversation>, Subscription)>,
    /// Where each conversation's field was drawn last (part 5): a picker the plugin opens under
    /// "<conversation>/field" stands above it.
    pub(in crate::plugins::ui::view) conversation_fields:
        HashMap<String, Rc<std::cell::Cell<Option<Bounds<Pixels>>>>>,
    /// Galleries by element id (API 0.5): views of their own, drawing only the squares on screen.
    pub(in crate::plugins::ui::view) galleries: HashMap<String, (Entity<Gallery>, Subscription)>,
    /// The view has a gallery: in a dialog, the dialog is as tall as it may be and the gallery
    /// takes the height left, scrolling by itself (what is on screen is what it says).
    pub(in crate::plugins::ui::view) holds_gallery: bool,
    /// Toggles the user flipped, until the plugin's next view says how they are.
    pub(in crate::plugins::ui::view) toggled: HashMap<String, bool>,
    /// Elements with a tree inside (by index in the view): they take the height left.
    pub(in crate::plugins::ui::view) holds_tree: Vec<bool>,
    /// Which elements have a tree of cards inside them: a row of them scrolls sideways.
    pub(in crate::plugins::ui::view) holds_cards: Vec<bool>,
    /// The width of each properties list's labels column (by element id), measured when the view
    /// is drawn: the longest label, within [`PROPERTY_LABEL_SHARE`](crate::plugins::ui::view::PROPERTY_LABEL_SHARE) of the list.
    pub(in crate::plugins::ui::view) label_widths: HashMap<String, f32>,
    /// Each property's label and value as they fit their columns, "…" at the end of a longer
    /// one (by "<list>/<property>"): gpui's own ellipsis keeps the first measure of a line that
    /// doesn't wrap, made before the width was known.
    pub(in crate::plugins::ui::view) property_texts: HashMap<String, (String, Vec<Span>)>,
    /// The content without trees scrolls as a whole.
    pub(in crate::plugins::ui::view) scroll: ScrollHandle,
    /// When a click on a row without children last opened it: the plugin's answer
    /// (`editors.open`) leaves the keyboard here, as the file tree's single click does.
    pub(in crate::plugins::ui::view) click_opened: Option<Instant>,
    /// Where each element was drawn last (by id): a plugin's picker opens under one.
    pub(in crate::plugins::ui::view) element_bounds: Rc<RefCell<HashMap<String, Bounds<Pixels>>>>,
    /// The content's visible area, last drawn: an element scrolled out of it isn't an anchor.
    pub(in crate::plugins::ui::view) content_bounds: Rc<std::cell::Cell<Option<Bounds<Pixels>>>>,
    /// The field that had the keyboard when the view was last drawn (its focus ring).
    pub(in crate::plugins::ui::view) focused_field: Option<String>,
    /// A dialog's new view brought fields while none had the keyboard, or took away the one that
    /// had it: the first field takes the keyboard at the next frame.
    pub(in crate::plugins::ui::view) refocus: bool,
    /// When the plugin last switched to another screen ([`another_screen`](crate::plugins::ui::view::another_screen)): it fades in.
    pub(in crate::plugins::ui::view) screen_since: Option<Instant>,
    /// The plugin hears API 0.5's `cancelled` (Esc in a text field); an older one's Esc stays
    /// Flux's (back to the editor).
    pub(in crate::plugins::ui::view) hears_cancel: bool,
}
