//! Editor rendering. Each frame draws only the visible rows, so the cost of a frame doesn't depend
//! on the file size. With soft wraps (part 10.5) a line takes several display rows
//! ([`crate::wrap`]): the layout is by rows, and whatever is drawn over the text (selections,
//! matches, problems, the caret) finds its rows here.

/// The structs, one per file.
mod structs {
    pub(super) mod editor_element;
    pub(super) mod layout_cache;
    pub(super) mod line_rows;
    pub(super) mod prepaint_state;
    pub(super) mod row_layout;
    pub(super) mod segment;
    pub(super) mod shown;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    pub(super) mod autoscrolling;
    pub(super) mod current_line;
    pub(super) mod editor_element;
    pub(in crate::ui) mod gutter;
    pub(super) mod layout_cache;
    pub(super) mod line_numbers;
    pub(super) mod row_layout;
    pub(super) mod sharing;
    pub(super) mod shown;
}

pub use structs::editor_element::EditorElement;
pub use structs::layout_cache::LayoutCache;
pub use structs::prepaint_state::PrepaintState;
pub use structs::row_layout::RowLayout;
pub use structs::segment::Segment;
pub use structs::shown::Shown;

pub(in crate::ui) use implementations::gutter;
use structs::line_rows::LineRows;
