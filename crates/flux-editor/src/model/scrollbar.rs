//! The editor's scrollbar as data: the marks of the whole document by line and laid out on the
//! lane (as IntelliJ lays out its error stripe), merged into quads by column and color, found under
//! the mouse; the rows' scale, the thumbs' length and how much of them shows; what the marks'
//! tooltip lists.

/// The enums, one per file.
mod enums {
    pub(super) mod column;
    pub(super) mod hover_item;
    pub(super) mod kind;
    pub(super) mod mark_kind;
}
/// The structs, one per file.
mod structs {
    pub(super) mod drag;
    pub(super) mod fnv_hasher;
    pub(super) mod hover;
    pub(super) mod laid_marks;
    pub(super) mod line_mark;
    pub(super) mod line_marks;
    pub(super) mod pixel_mark;
    pub(super) mod row_scale;
    pub(super) mod thumb;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    pub(super) mod column;
    pub(super) mod fnv_hasher;
    pub(super) mod mark_kind;
    pub(super) mod marks;
    pub(super) mod marks_tooltip;
    pub(super) mod row_scale;
    pub(super) mod thumb;
    pub(super) mod thumbs;
}

pub use enums::column::Column;
pub use enums::hover_item::HoverItem;
pub use enums::kind::Kind;
pub use enums::mark_kind::MarkKind;
pub use implementations::marks::{
    CARET_HEIGHT, MIN_MARK, laid_key, layout_marks, mark_quads, marks_at, quad_bounds,
};
use implementations::marks::{CHANGES, MATCHES, PROBLEMS};
pub use implementations::marks_tooltip::change_text;
use implementations::thumbs::MIN_THUMB;
pub use implementations::thumbs::{FADE, HOLD, thumb_alpha};
pub use structs::drag::Drag;
pub use structs::fnv_hasher::Fnv;
pub use structs::hover::Hover;
pub use structs::laid_marks::LaidMarks;
pub use structs::line_mark::LineMark;
pub use structs::line_marks::LineMarks;
pub use structs::pixel_mark::PixelMark;
pub use structs::row_scale::RowScale;
pub use structs::thumb::Thumb;
