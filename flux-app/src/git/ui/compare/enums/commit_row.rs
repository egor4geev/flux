/// A row of the commit list: a section's header, or a commit of the section.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::git::ui::compare) enum CommitRow {
    /// `true` — commits of the target that the current branch lacks.
    Header(bool),
    Commit(bool, usize),
}
