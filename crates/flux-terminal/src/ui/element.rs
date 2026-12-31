//! Terminal drawing. Each frame takes a fresh [`flux_term::Content`] snapshot of the visible rows
//! and draws, bottom to top: cell backgrounds, the selection and search matches, the text, its
//! underlines and strike-throughs, the link under the mouse, the cursor, an IME composition, and a
//! scroll thumb while the view is scrolled back. The grid follows the element's size (the program
//! gets SIGWINCH).
//!
//! Text is laid out in runs of adjacent cells with the same style, each placed at its first cell,
//! so the font's own advances never shift the grid: a character that doesn't take exactly one cell
//! in the code font (a wide CJK or emoji character, a fallback glyph such as a Nerd Font icon in a
//! prompt) gets a run of its own, and what follows starts at its own cell again.

/// The enums, one per file.
mod enums {
    pub(super) mod decoration_kind;
}
/// The structs, one per file.
mod structs {
    pub(super) mod composition;
    pub(super) mod cursor_glyph;
    pub(super) mod decoration;
    pub(super) mod metrics;
    pub(super) mod prepaint_state;
    pub(super) mod terminal_element;
    pub(super) mod terminal_layout;
}
/// The code: the methods and trait impls of the types above (named as their files), and the
/// drawing by purpose: the text, the rectangles, the lines over the text.
mod implementations {
    pub(super) mod decorations;
    mod metrics;
    pub(super) mod quads;
    mod terminal_element;
    mod terminal_layout;
    pub(super) mod text_shaping;
}

use enums::decoration_kind::DecorationKind;
use implementations::decorations::{link_underline, paint_decoration, text_decorations};
use implementations::quads::{
    cell_backgrounds, match_quads, row_span, scroll_thumb, selection_quads,
};
use implementations::text_shaping::{cell_at, run, shape, styled_font, text_runs};
use structs::composition::Composition;
use structs::cursor_glyph::CursorGlyph;
use structs::decoration::Decoration;
pub(crate) use structs::metrics::Metrics;
use structs::prepaint_state::PrepaintState;
pub(crate) use structs::terminal_element::TerminalElement;
pub(crate) use structs::terminal_layout::TerminalLayout;
