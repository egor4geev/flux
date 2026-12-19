/// The groups of the list, top to bottom.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(in crate::agents) enum Section {
    Now,
    Recent,
    Week,
    All,
}
