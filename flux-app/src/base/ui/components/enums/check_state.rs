/// A checkbox: on, off, or partly on (a file with some of its changes in the commit).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CheckState {
    Checked,
    Partial,
    Unchecked,
}
