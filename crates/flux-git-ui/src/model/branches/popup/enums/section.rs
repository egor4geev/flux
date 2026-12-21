/// A part of a repository's branches.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Section {
    Recent,
    Local,
    Remote,
    Tags,
}
