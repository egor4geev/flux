use gpui::SharedString;

/// What the variables of a line hold while the program stands: shown after the line, no part of the
/// text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InlineValue {
    /// From 0. It follows the edits; an edit of the line itself takes the value away.
    pub line: usize,
    pub text: SharedString,
    /// Not what it was at the stop before.
    pub changed: bool,
}
