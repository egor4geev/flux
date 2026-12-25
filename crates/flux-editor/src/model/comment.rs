//! Line (`⌘/`) and block (`⌥⌘/`) comment toggling for the editor, using each language's comment
//! markers (and the active injection layer when the caret is inside an embedded language).

/// The structs, one per file.
mod structs {
    pub(super) mod comment_syntax;
}
/// Language comment tables and toggle transactions.
mod implementations {
    pub(super) mod jsx;
    pub(super) mod syntax;
    pub(super) mod toggle;
}

pub use implementations::syntax::{active_language_name, comment_syntax};
pub use implementations::toggle::{toggle_block_comment, toggle_line_comment};
pub use structs::comment_syntax::CommentSyntax;
