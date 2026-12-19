#[derive(Debug, Clone, PartialEq)]
pub enum Marker {
    Bullet,
    /// "1.", "2)": the number as written.
    Number(String),
    /// A task (`- [ ]`, `- [x]`): checked or not.
    Task(bool),
}
