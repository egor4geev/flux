/// How an answer button looks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AnswerLook {
    /// The recommended answer: always in accent; ⌘↵ takes it.
    Recommended,
    Plain,
    /// Leads to writing an answer: without a frame.
    Quiet,
}
