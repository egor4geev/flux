/// How much of a strip's buttons its line has room for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LiveFit {
    /// Signs and words.
    Full,
    Words,
    /// The main one in words, the others are signs.
    Main,
    Signs,
}
