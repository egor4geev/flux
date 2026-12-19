use crate::agents::model::transcript::LineKind;

/// A line of an edit's change.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::agents) struct PatchLine {
    pub kind: LineKind,
    /// 1-based numbers in the old and the new text.
    pub old: Option<usize>,
    pub new: Option<usize>,
    pub text: String,
}
