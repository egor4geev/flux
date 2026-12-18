//! What the UI draws: a snapshot of the visible rows with colors already resolved, the cursor, the
//! selection, and the terminal modes that change how input is encoded.
//!
//! One item per file: `enums/` and `structs/` hold the types (one type per file),
//! `implementations/` their methods and conversions (one function per file).

/// The enums, one per file.
mod enums {
    pub(super) mod cursor_shape;
    pub(super) mod mouse_mode;
    pub(super) mod underline;
}
/// The structs, one per file.
mod structs {
    pub(super) mod cell_flags;
    pub(super) mod cursor;
    pub(super) mod grid_point;
    pub(super) mod palette;
    pub(super) mod render_cell;
    pub(super) mod rgb_color;
    pub(super) mod screen_snapshot;
    pub(super) mod selection_bounds;
    pub(super) mod term_mode;
}
/// The methods and conversions of the types above, one function per file.
mod implementations {
    mod cell_flags_from_alacritty;
    mod cell_flags_is_plain;
    mod grid_point_new;
    mod palette_cell_color;
    mod palette_color_by_index;
    mod palette_named_color;
    mod palette_requested_color;
    mod palette_xterm_default;
    mod rgb_color_dimmed;
    mod rgb_color_from_alacritty;
    mod rgb_color_new;
    mod rgb_color_to_alacritty;
    mod screen_snapshot_grid_line;
    mod screen_snapshot_viewport_row;
    mod selection_bounds_contains;
    mod term_mode_from_alacritty;
}

pub use enums::cursor_shape::CursorShape;
pub use enums::mouse_mode::MouseMode;
pub use enums::underline::Underline;
pub use structs::cell_flags::CellFlags;
pub use structs::cursor::Cursor;
pub use structs::grid_point::GridPoint;
pub use structs::palette::Palette;
pub use structs::render_cell::RenderCell;
pub use structs::rgb_color::Rgb;
pub use structs::screen_snapshot::Content;
pub use structs::selection_bounds::SelectionBounds;
pub use structs::term_mode::TermMode;
