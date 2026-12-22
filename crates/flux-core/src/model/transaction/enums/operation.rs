#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Operation {
    /// Skip `n` characters without changing them.
    Retain(usize),
    /// Delete `n` characters.
    Delete(usize),
    /// Insert a string.
    Insert(String),
}
