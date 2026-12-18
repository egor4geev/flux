//! A plugin's tool window in the island on the right (stage 8, ADR-029): the plugin describes its
//! content as elements (`flux_plugin::api::ui::View`: a toolbar, a tree, text, Markdown, buttons,
//! fields, switches), and this view draws them in the design system — plugins look like Flux.
//! What the user does comes back to the plugin as [`PluginViewEvent::Input`]. The elements keep
//! their state between views by id: a field's text, the scroll, the expanded and selected rows.
//!
//! The window looks like the Notifications window: the title and the hide button in the header,
//! the width shared by the island's windows and dragged by its left edge. Text, fields and buttons
//! line up with the title; a tree spans the island like the file tree and takes the height left.
//!
//! Keys (context "PluginView"): ↑/↓, Home/End, PgUp/PgDn select rows of the tree, → expands a row
//! (or goes to its first child), ← collapses it (or goes to its parent), ↵ opens it; ↵ in a field
//! submits it — in a multi-line one (API 0.3) ↵ starts a line and ⌘↵ submits; ⇥ goes to the next
//! field; Esc returns to the editor, ⇧Esc hides the window.
//!
//! API 0.3 (part 10.3): a badge — a colored label, with ▾ a button (a status that offers its
//! transitions); where each element was drawn, for a plugin's picker opened under it. A window of
//! the manifest's `location = "editor"` is drawn as a tab among the editor's ([`Chrome::Tab`]):
//! the full width of the editor's island, no header, no resize handle — the tab names it.
//!
//! Motion (ADR-040): hover and press styles fade (the parts they light up have ids); a selected
//! row's color crossfades as the keyboard leaves the list or comes back, while a selection moved
//! with the keys is at its color at once. On a later view of the same screen, the rows that came
//! unfold and a card moved to another column of a board slides in from that column's side — the
//! times are kept by the tree's state ([`Arrival`]): a `uniform_list` recycles its rows. Another
//! screen (a list → a task's details) fades in as a whole.

/// The enums, one per file.
mod enums {
    pub(super) mod chrome;
    pub(super) mod field_input;
    pub(super) mod parent;
    pub(super) mod plugin_view_event;
    pub(super) mod tree_move;
}
/// The structs, one per file.
mod structs {
    pub(super) mod arrival;
    pub(super) mod dragged_edge;
    pub(super) mod field;
    pub(super) mod markdown;
    pub(super) mod plugin_view;
    pub(super) mod row_motion;
    pub(super) mod rows_look;
    pub(super) mod tree_state;
    pub(super) mod visible;
}
/// Methods, trait implementations and free functions.
mod implementations {
    mod arrival;
    pub(super) mod bindings;
    pub(super) mod card_layout;
    pub(super) mod content;
    pub(super) mod controls;
    mod dragged_edge;
    mod field_input;
    pub(super) mod measurement;
    pub(super) mod plugin_view;
    mod row_motion;
    pub(super) mod styling;
    mod tree_state;
    pub(super) mod viewport;
}

pub use enums::chrome::Chrome;
use enums::field_input::FieldInput;
use enums::parent::Parent;
pub use enums::plugin_view_event::PluginViewEvent;
use enums::tree_move::TreeMove;
pub use implementations::bindings::init;
pub(crate) use implementations::bindings::{
    Activate, CancelField, Collapse, Expand, Find, FindNext, FindPrevious, FocusNextField,
    FocusPreviousField, NewLine, RunRowAction, SelectFirst, SelectLast, SelectNext, SelectNextPage,
    SelectPrevious, SelectPreviousPage, SubmitField,
};
use implementations::bindings::{CONTEXT, FIELD_CONTEXT, LINES_CONTEXT};
use implementations::card_layout::{
    CARD_DETAIL_LINE, CARD_GAP, CARD_LINE_HEIGHT, CARD_PADDING_Y, CARD_SUBTITLE_LINE,
    CARD_TAGS_GAP, CARD_TAGS_LINE, ROW_ACTION_HEIGHT, card_height,
};
use implementations::content::{MAX_DEPTH, holds_cards, holds_tree};
use implementations::controls::{
    count_pill, empty_state, fitting_tags, indent_guides, mention_mark, resize_handle,
    selection_colors, tag_badge, text_button_with_icon,
};
use implementations::measurement::{cut_spans, cut_to, fit_widths, label_column_width};
use implementations::plugin_view::{
    CHEVRON_WIDTH, PROPERTY_LABEL_MIN_WIDTH, PROPERTY_LABEL_SHARE, ROW_HEIGHT, TAG_GAP,
    TWO_LINE_HEIGHT,
};
use implementations::styling::styled;
pub(crate) use implementations::styling::tone_color;
pub(crate) use implementations::viewport::single_line;
use implementations::viewport::{another_screen, came_in, in_sight, own_axis_only, record_area};
use structs::arrival::Arrival;
use structs::dragged_edge::DraggedEdge;
use structs::field::Field;
use structs::markdown::Markdown;
pub use structs::plugin_view::PluginView;
use structs::row_motion::RowMotion;
use structs::rows_look::RowsLook;
use structs::tree_state::TreeState;
use structs::visible::Visible;
