//! Soft wraps (part 10.5): which display rows each line of a document takes. Without soft wrap a
//! line is one row; with it, a long line continues on the next rows at the editor's width, as
//! JetBrains IDEs do (Settings → Editor → Soft Wraps; ⌃⌥W switches it for one editor).
//!
//! A line wraps at word starts (after spaces), else after punctuation (`,` `.` `/` `)` …) and
//! between wide characters (CJK), else inside the word; spaces at a wrap stay at the end of the
//! row. The wrapped parts start at the line's indent ("Use original line's indent for wrapped
//! fragments") plus an additional indent. Widths are the code font's advances of the characters
//! (measured once each), so the rows match what the text system draws.
//!
//! The map is incremental: an edit wraps again only the lines it touched; a new width wraps every
//! line (a code line that fits is counted without measuring its characters).
//!
//! A host that shows the editor as a part of itself may hide lines and add empty rows ([`Gap`]): the
//! diff viewer folds what didn't change and keeps its two sides level.

/// The enums, one per file.
mod enums {
    pub(super) mod widths;
}
/// The structs, one per file.
mod structs {
    pub(super) mod anchor;
    pub(super) mod gap;
    pub(super) mod gaps;
    pub(super) mod item;
    pub(super) mod line_wraps;
    pub(super) mod measure;
    pub(super) mod placed_gap;
    pub(super) mod row_span;
    pub(super) mod wrap_map;
    pub(super) mod wrap_params;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    pub(super) mod anchor;
    pub(super) mod gaps;
    pub(super) mod line_wrapping;
    pub(super) mod measure;
    pub(super) mod widths;
    pub(super) mod wrap_keys;
    pub(super) mod wrap_map;
    pub(super) mod wrap_masks;
    pub(super) mod wrap_update;
}

pub use implementations::wrap_keys::ToggleSoftWrap;
pub use implementations::wrap_keys::init;
pub use implementations::wrap_masks::masks_text;
pub use implementations::wrap_masks::matches_masks;
pub use implementations::wrap_masks::parse_masks;
pub use implementations::wrap_update::update;
pub use structs::anchor::Anchor;
pub use structs::gap::Gap;
pub use structs::gaps::Gaps;
pub use structs::line_wraps::LineWraps;
pub use structs::measure::Measure;
pub use structs::row_span::RowSpan;
pub use structs::wrap_map::WrapMap;
pub use structs::wrap_params::WrapParams;

use enums::widths::Widths;
use implementations::line_wrapping::{char_advance, line_chars, measure_line, wrap_items};
use implementations::wrap_update::LINES_PER_FRAME;
use structs::item::Item;
use structs::placed_gap::PlacedGap;
