use flux_core::Rope;

/// tree-sitter points for non-decreasing byte offsets into the text.
///
/// ropey splits lines not only on `\n` but also on a lone `\r`, VT, FF, NEL, U+2028 and U+2029. If
/// the text has no such "foreign" line breaks (ropey has exactly one more line than there are
/// `\n`), a ropey line is a tree-sitter line, and a point is found in O(log n). Otherwise, a plain
/// pass over the text from the start to the last edit: O(n), but such files are rare.
pub(in crate::model::edit) enum Points<'a> {
    Lines(&'a Rope),
    Scan {
        text: &'a Rope,
        /// How far the text has been scanned.
        byte: usize,
        /// How many `\n` were encountered before `byte`.
        row: usize,
        /// The byte immediately after the last `\n` before `byte`.
        row_start: usize,
    },
}
