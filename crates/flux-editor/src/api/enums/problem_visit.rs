/// What shows at a problem the Problems panel goes to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProblemVisit {
    /// Only the caret.
    Place,
    /// The problem's popup, as F2 shows it.
    Explain,
    /// The context actions (⌥↵).
    Fix,
}
