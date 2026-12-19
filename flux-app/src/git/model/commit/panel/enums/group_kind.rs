use std::hash::Hash;

use gpui::EntityId;

/// The groups of a repository's changes, in this order (the Claude changelists after the
/// conflicts, in the order of the sessions).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum GroupKind {
    /// Conflicted files of a merge, rebase, cherry-pick or unstash.
    Conflicts,
    /// The files a Claude session changed (part 9.2).
    Claude(EntityId),
    Changes,
    Unversioned,
}
