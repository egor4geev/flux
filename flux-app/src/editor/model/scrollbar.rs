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

pub(in crate::editor) use enums::column::Column;
pub(in crate::editor) use enums::hover_item::HoverItem;
pub(in crate::editor) use enums::kind::Kind;
pub(in crate::editor) use enums::mark_kind::MarkKind;
pub(in crate::editor) use implementations::marks::{
    CARET_HEIGHT, MIN_MARK, laid_key, layout_marks, mark_quads, marks_at, quad_bounds,
};
use implementations::marks::{CHANGES, MATCHES, PROBLEMS};
pub(in crate::editor) use implementations::marks_tooltip::change_text;
use implementations::thumbs::MIN_THUMB;
pub(in crate::editor) use implementations::thumbs::{FADE, HOLD, thumb_alpha};
pub(in crate::editor) use structs::drag::Drag;
pub(in crate::editor) use structs::fnv_hasher::Fnv;
pub(in crate::editor) use structs::hover::Hover;
pub(in crate::editor) use structs::laid_marks::LaidMarks;
pub(in crate::editor) use structs::line_mark::LineMark;
pub(in crate::editor) use structs::line_marks::LineMarks;
pub(in crate::editor) use structs::pixel_mark::PixelMark;
pub(in crate::editor) use structs::row_scale::RowScale;
pub(in crate::editor) use structs::thumb::Thumb;
