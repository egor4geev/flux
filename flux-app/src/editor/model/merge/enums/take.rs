/// What happened to a side's change in a block.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Take {
    /// Not decided yet: a conflict's side shows its arrow and cross.
    Pending,
    /// In the result.
    Applied,
    /// Left out (or the side didn't change these lines).
    Ignored,
}
