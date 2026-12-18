/// A tab's syntax tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TreeFacts {
    pub language: String,
    pub nodes: usize,
}
