/// Why a folder can't have this name, on macOS or on Windows: a project moves between them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum NameError {
    Empty,
    /// `.` and `..`.
    Dots,
    /// A path, absolute or not, instead of a name.
    Separator,
    /// A character Windows refuses, or a control one.
    Character(char),
    /// `CON`, `aux.txt`.
    Reserved,
    /// A dot at the end: Windows drops it.
    Ending,
    TooLong,
}
