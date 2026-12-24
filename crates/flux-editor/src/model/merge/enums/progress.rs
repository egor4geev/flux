/// What is left to decide in the file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Progress {
    /// So many conflicts wait.
    Conflicts(usize),
    /// No conflicts, but so many changes of one side aren't decided.
    Changes(usize),
    Done,
}
