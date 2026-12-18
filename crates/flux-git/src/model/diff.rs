//! Diffs of two texts, without git: the gutter markers and the diff viewer compare the unsaved text
//! of a document with its HEAD version as you type.
//!
//! Lines are compared by the histogram algorithm with git's indent heuristic (`imara-diff`), so the
//! blocks match what `git diff` shows. Inside a modified block, words are compared by Myers (the
//! histogram algorithm is poor on small alphabets): runs of letters, digits and `_`, runs of
//! whitespace, and single other characters.

/// The structs, one per file.
mod structs {
    pub(super) mod hunk;
}
/// Methods by type and free functions by purpose.
mod implementations {
    mod hunk;
    pub(super) mod patch_application;
    pub(super) mod text_comparison;
}

pub use crate::api::HunkKind;
pub use implementations::patch_application::apply_hunks;
pub use implementations::text_comparison::diff_lines;
pub(crate) use implementations::text_comparison::diff_tokens;
pub use implementations::text_comparison::diff_words;
pub(crate) use implementations::text_comparison::line_ranges;
pub(crate) use implementations::text_comparison::words;
pub use structs::hunk::Hunk;
