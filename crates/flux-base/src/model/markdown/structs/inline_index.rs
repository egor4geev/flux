use std::collections::HashMap;

/// Precomputed single-pass index over an inline char slice so delimiter matching (`:color[…]`,
/// `==…==`, `~~…~~`, `[link](url)`, backtick runs) stays O(N) / O(N log N) even on deep nesting
/// or thousands of unclosed markers.
pub(in crate::model::markdown) struct InlineIndex {
    /// Sorted start indices of exact-length backtick runs, keyed by run length.
    pub(in crate::model::markdown) backticks: HashMap<usize, Vec<usize>>,
    /// Matching `]` index for each matched `[` (respecting escapes, code spans, and blank lines).
    pub(in crate::model::markdown) brackets: HashMap<usize, usize>,
    /// Matching `)` index for each matched `(` (for link targets).
    pub(in crate::model::markdown) parens: HashMap<usize, usize>,
    /// Sorted start indices of valid closing `==` delimiters outside escapes and code spans.
    pub(in crate::model::markdown) marker_closers: Vec<usize>,
    /// Sorted start indices of valid closing `~~` delimiters outside escapes and code spans.
    pub(in crate::model::markdown) strike_closers: Vec<usize>,
    /// Sorted indices of the second `\n` in each blank line (`\n\n`).
    pub(in crate::model::markdown) blank_lines: Vec<usize>,
}
