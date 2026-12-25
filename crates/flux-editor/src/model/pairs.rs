//! Auto-closing bracket and quote pairs, pair deletion on Backspace, and smart indentation on
//! Enter after `{`.

/// Auto-pair typing, closing skip-over, pair backspace, and smart newline indentation.
mod implementations {
    pub(super) mod auto_pair;
    pub(super) mod newline;
}

pub use implementations::auto_pair::{delete_pair, type_pair};
pub use implementations::newline::insert_newline;
