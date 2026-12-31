/// The line where the program being debugged stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExecutionMark {
    /// From 0. It follows the edits.
    pub line: usize,
    /// The program is in this frame; otherwise it is one that called it, and the line is calmer.
    pub top: bool,
}
