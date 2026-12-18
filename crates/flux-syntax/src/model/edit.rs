//! [`ChangeSet`] (positions in characters) → [`InputEdit`] for tree-sitter (UTF-8 bytes and "line,
//! byte within the line" points).
//!
//! Edits are computed in the coordinates of the *old* text and in ascending order of position, but
//! are applied to the tree in reverse order: the edit applied first lies to the right of all the
//! others and doesn't shift their coordinates (like `generate_edits` in Helix).
//!
//! Points follow tree-sitter's rules: lines are split only on `\n`, and the column is counted in
//! **bytes** from the last `\n`. The tree-sitter lexer counts them the same way, and external
//! scanners that use `get_column` (heredoc in bash) rewind `byte - column` to the start of the
//! line, so an inexact column breaks incremental parsing.

/// The enums, one per file.
mod enums {
    pub(super) mod points;
}
/// The structs, one per file.
mod structs {
    pub(super) mod edit_batch;
}
/// Type implementations and related functions.
mod implementations {
    pub(super) mod input_edits;
    mod points;
}

use enums::points::Points;
pub(crate) use implementations::input_edits::input_edits;
pub(crate) use structs::edit_batch::EditBatch;
