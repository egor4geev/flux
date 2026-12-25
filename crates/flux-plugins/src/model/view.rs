//! A plugin view's tree state, selection, layout, screen changes and focus order.

/// The enums, one per file.
mod enums {
    pub(super) mod tree_move;
}
/// The structs, one per file.
mod structs {
    pub(super) mod arrival;
    pub(super) mod tree_state;
    pub(super) mod visible;
}
/// Methods and free functions.
mod implementations {
    mod arrival;
    pub(super) mod card_layout;
    pub(super) mod content;
    pub(super) mod measurement;
    mod tree_state;
    pub(super) mod viewport;
}

pub(crate) use enums::tree_move::TreeMove;
use implementations::card_layout::card_height;
pub(crate) use implementations::card_layout::{
    CARD_DETAIL_LINE, CARD_GAP, CARD_LINE_HEIGHT, CARD_PADDING_Y, CARD_SUBTITLE_LINE,
    CARD_TAGS_GAP, CARD_TAGS_LINE, ROW_ACTION_HEIGHT, ROW_HEIGHT, TWO_LINE_HEIGHT,
};
pub(crate) use implementations::content::{
    MAX_DEPTH, Styles, card_columns, header_toolbar, holds_cards, holds_tree, look_at,
    on_scrolled_page, over_landscape, strips, sync_tree,
};
pub(crate) use implementations::measurement::{
    PROPERTY_LABEL_MIN_WIDTH, TAG_GAP, fit_widths, keep_bytes, label_column_width,
};
use implementations::viewport::came_in;
pub(crate) use implementations::viewport::single_line;
pub(crate) use implementations::viewport::{
    DEFAULT_PAGE_ROWS, another_screen, in_sight, next_field, page_rows,
};
pub(crate) use structs::arrival::Arrival;
pub(crate) use structs::tree_state::TreeState;
pub(crate) use structs::visible::Visible;
