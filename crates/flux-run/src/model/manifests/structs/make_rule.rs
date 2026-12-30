/// A target of a `Makefile`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::model) struct MakeRule {
    pub(in crate::model) name: String,
    /// The first and the last line, from 0.
    pub(in crate::model) line: usize,
    pub(in crate::model) end: usize,
    /// What it is made of.
    pub(in crate::model) needs: Vec<String>,
}
