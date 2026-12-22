//! Sections, search, grid layout and visible items of the conversation panel.

/// The enums, one per file.
mod enums {
    pub(super) mod row;
}
/// The structs, one per file.
mod structs {
    pub(super) mod emoji_section;
}
/// Methods, trait implementations and free functions.
mod implementations {
    pub(super) mod grid;
    pub(super) mod sections;
    pub(super) mod tabs;
}

pub(crate) use enums::row::Row;
pub(crate) use implementations::grid::{
    EMOJI_CELL, GIF_GAP, INSET, STICKER_CELL, STICKER_ROW, STICKER_SIZE, WIDTH, emoji_rows,
    gif_layout, gif_width, plugin_rows,
};
pub(crate) use implementations::sections::{
    emoji_sections, replace_items, row_of, section_of, visible_items,
};
pub(crate) use implementations::tabs::{search_placeholder, slot, tab_title};
pub(crate) use structs::emoji_section::EmojiSection;
