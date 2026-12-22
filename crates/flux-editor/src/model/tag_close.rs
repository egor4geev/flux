//! Synchronous tag auto-closing powered by tree-sitter (HTML, Vue, Svelte, Astro, Angular,
//! JSX/TSX):
//! - typing `>` after `<div` inserts `</div>` behind the caret (`<div>|</div>`);
//! - typing `/` after `<` completes the nearest unclosed tag (`</div|>` / `</div>|`).
//!
//! Uses the active grammar and parse tree (including injection layers) so strings, comments,
//! `<style>`, non-JSX `<script>`, TypeScript generics, binary comparisons, void HTML elements,
//! self-closing `/>` tags, and already-closed tags are left untouched.

/// The enums, one per file.
mod enums {
    pub(super) mod tag_syntax;
    pub(super) mod tag_token;
}
/// The code: tree-sitter context checks, tag scanning/balancing, and transaction builder.
mod implementations {
    pub(super) mod auto_close;
    pub(super) mod scanning;
    pub(super) mod syntax_context;
}

pub use enums::tag_syntax::TagSyntax;
pub use implementations::auto_close::auto_close;
