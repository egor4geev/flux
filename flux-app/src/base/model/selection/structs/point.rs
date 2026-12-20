/// A place in a message's text: the text's index in drawing order, a byte in it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Point {
    pub text: usize,
    pub byte: usize,
}
