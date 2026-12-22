/// The editor the user works in, as the message mentions it (`@src/main.rs#L12-20`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EditorContext {
    /// Relative to the project root when inside it.
    pub path: String,
    /// The selected lines, 1-based, inclusive; `None` — no selection (the file itself).
    pub lines: Option<(usize, usize)>,
}
