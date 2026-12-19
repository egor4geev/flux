//! A Markdown code block with its highlights (`base::markdown`).

use flux_syntax::HighlightSpan;

#[derive(Debug, Clone, PartialEq)]
pub struct CodeBlock {
    /// The first word of the fence's info string, lowercased ("rust"); `None` without one.
    pub language: Option<String>,
    /// Without the final line break.
    pub text: String,
    /// Highlight spans of each line, filled by [`highlight`]; empty without a known language.
    ///
    /// [`highlight`]: crate::base::markdown::highlight
    pub highlights: Vec<Vec<HighlightSpan>>,
}
