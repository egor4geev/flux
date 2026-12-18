/// What happens to a commit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RebaseAction {
    Pick,
    /// Pick with a new message ([`RebaseEntry::message`]).
    ///
    /// [`RebaseEntry::message`]: crate::RebaseEntry::message
    Reword,
    /// Pick and stop: the user amends the commit, then continues.
    Edit,
    /// Melds into the commit above it in the plan (the previous one); the messages are joined — or
    /// replaced by [`RebaseEntry::message`] of the last commit of the run.
    ///
    /// [`RebaseEntry::message`]: crate::RebaseEntry::message
    Squash,
    /// Melds into the previous commit, keeping its message.
    Fixup,
    Drop,
}
