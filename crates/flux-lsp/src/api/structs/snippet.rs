//! A parsed completion snippet.

use std::ops::Range;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Snippet {
    /// Text with placeholders replaced by their default text, `$0`/`$1` removed, escapes resolved.
    pub text: String,
    /// Tab stops in order (`$1`, `$2`, …, then `$0`), as character ranges in `text`: a placeholder's
    /// default text, or an empty range. The first one is where the cursor (selection) goes. A
    /// snippet with tab stops but without `$0` gets one at the end of the text; a snippet without
    /// tab stops has none (the cursor goes to the end).
    pub tabstops: Vec<Range<usize>>,
}
