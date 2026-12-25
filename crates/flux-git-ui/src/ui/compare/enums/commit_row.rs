/// A row of the commit list: a section's header, a commit of the section, or the note that it has none.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::ui::compare) enum CommitRow {
    /// `true` — commits of the left side that the right one lacks.
    Header(bool),
    Commit(bool, usize),
    Nothing,
}
