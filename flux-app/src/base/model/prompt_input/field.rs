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
pub(in crate::base) use implementations::editing::{line_start_range, text_to_send};
pub(in crate::base) use implementations::lines::{char_to_byte, drawn};
pub(in crate::base) use implementations::text_cleanup::{is_only_breaks, normalize};
use structs::drawn_line::DrawnLine;
pub(in crate::base) use structs::geometry::Geometry;
pub use structs::look::Look;
pub(in crate::base) use structs::row::Row;
pub(in crate::base) use structs::stretches::Stretches;
