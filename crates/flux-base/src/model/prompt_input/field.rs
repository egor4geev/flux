//! Prompt text, styling, drawn rows and cursor geometry.

mod structs {
    pub(super) mod drawn_line;
    pub(super) mod geometry;
    pub(super) mod look;
    pub(super) mod row;
    pub(super) mod stretches;
}
mod implementations {
    pub(super) mod editing;
    pub(super) mod geometry;
    pub(super) mod lines;
    pub(super) mod stretches;
    pub(super) mod text_cleanup;
}

pub use implementations::editing::Styling;
pub use implementations::editing::{line_start_range, text_to_send};
pub use implementations::lines::{char_to_byte, drawn};
pub use implementations::text_cleanup::{is_only_breaks, normalize};
use structs::drawn_line::DrawnLine;
pub use structs::geometry::Geometry;
pub use structs::look::Look;
pub use structs::row::Row;
pub use structs::stretches::Stretches;
