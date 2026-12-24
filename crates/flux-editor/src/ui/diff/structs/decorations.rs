use std::ops::Range;

use gpui::Hsla;

// --- Decorations: what the viewer draws in an editor ---

/// What a host view draws in an editor for one frame.
#[derive(Debug, Clone, Default)]
pub struct Decorations {
    /// Whole lines (zero-based, half-open) with their background: changed blocks.
    pub lines: Vec<(Range<usize>, Hsla)>,
    /// Character ranges of the document with their background: changed words (each within a line).
    pub words: Vec<(Range<usize>, Hsla)>,
    /// Places where the other side has a block and this one has no lines: a thin line at the top of
    /// the line (at the end of the text past the last line).
    pub boundaries: Vec<(usize, Hsla)>,
    /// What the scrollbar marks: whole lines and their color; an empty range — a place between lines.
    pub marks: Vec<(Range<usize>, Hsla)>,
    /// Whole lines whose numbers stand out in a color: the current block.
    pub numbers: Option<(Range<usize>, Hsla)>,
    /// Whole lines at half strength: what the commit leaves out.
    pub quiet: Vec<Range<usize>>,
}
