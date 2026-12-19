//! The merge without a window: the three texts and their blocks (both sides merged against the
//! base, `flux_git::merge3`), what was taken from each side, the blocks following the result's
//! edits and recognized again on undo and redo, the lines mapped between the panes for scrolling
//! together, the panes' captions, the result as the file gets it, the magic wand, changed words.

/// The enums, one per file.
mod enums {
    pub(super) mod pane;
    pub(super) mod side;
    pub(super) mod take;
}
/// The structs, one per file.
mod structs {
    pub(super) mod block;
    pub(super) mod merge_model;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    pub(super) mod block;
    pub(super) mod captions;
    pub(super) mod merge_lines;
    pub(super) mod merge_model;
    pub(super) mod merge_texts;
    pub(super) mod side;
}

pub(crate) use enums::pane::Pane;
pub(crate) use enums::side::Side;
pub(crate) use enums::take::Take;
pub(crate) use implementations::captions::{captions, one_sided};
pub(in crate::editor) use implementations::merge_lines::{
    block_text, char_of_line, end_line, follow, join, line_count, line_ranges, start_line, touches,
};
pub(in crate::editor) use implementations::merge_texts::{
    LineSpans, WORD_DIFF_MAX_LINES, file_text, line_spans, simple_merge, word_ranges,
};
pub(crate) use structs::block::Block;
pub(crate) use structs::merge_model::MergeModel;
