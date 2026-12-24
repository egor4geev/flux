//! The merge without a window: the three texts and their blocks (both sides merged against the
//! base, `flux_git::merge3`), what was taken from each side, the blocks following the result's
//! edits and recognized again on undo and redo, the rows that keep the panes level, what is left to
//! decide and where to go next, the panes' captions, the result as the file gets it, the merge of
//! simple conflicts, changed words.

/// The enums, one per file.
mod enums {
    pub(super) mod pane;
    pub(super) mod progress;
    pub(super) mod side;
    pub(super) mod take;
    pub(super) mod tone;
}
/// The structs, one per file.
mod structs {
    pub(super) mod block;
    pub(super) mod levels;
    pub(super) mod merge_model;
    pub(super) mod spot;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    pub(super) mod block;
    pub(super) mod captions;
    pub(super) mod level_rows;
    pub(super) mod merge_lines;
    pub(super) mod merge_model;
    pub(super) mod merge_texts;
    pub(super) mod pane;
    pub(super) mod side;
}

pub use enums::pane::Pane;
pub use enums::progress::Progress;
pub use enums::side::Side;
pub use enums::take::Take;
pub use enums::tone::Tone;
pub use implementations::captions::{one_sided, side_labels, side_names};
pub use implementations::level_rows::level;
pub use implementations::merge_lines::{
    block_text, char_of_line, end_line, join, line_count, line_ranges, start_line, touches,
};
pub use implementations::merge_texts::{
    LineSpans, WORD_DIFF_MAX_LINES, file_text, line_spans, simple_merge, word_ranges,
};
pub use structs::block::Block;
pub use structs::levels::Levels;
pub use structs::merge_model::MergeModel;
pub use structs::spot::Spot;
