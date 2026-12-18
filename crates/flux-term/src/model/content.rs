//! What the UI draws: a snapshot of the visible rows with colors already resolved, the cursor, the
//! selection, and the terminal modes that change how input is encoded.
//!
//! The types apart from the code: `enums/` and `structs/` hold the types, one per file;
//! `implementations/` their methods and conversions, one file per type, named as the type's file.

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
/// The methods and conversions of the types above: one file per type.
mod implementations {
    mod cell_flags;
    mod grid_point;
    mod palette;
    mod rgb_color;
    mod screen_snapshot;
    mod selection_bounds;
    mod term_mode;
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
