/// Group sizes in the picker. Files remain virtual even for very large projects.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(in crate::search) struct FileRows {
    pub(in crate::search) recent: usize,
    pub(in crate::search) boards: usize,
    pub(in crate::search) other_boards: usize,
    pub(in crate::search) files: usize,
}
