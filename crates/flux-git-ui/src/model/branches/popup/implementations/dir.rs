use crate::model::branches::popup::Dir;

impl Dir {
    /// The branches in it, at any depth.
    pub(in crate::model::branches::popup) fn count(&self) -> usize {
        self.leaves.len() + self.dirs.values().map(Dir::count).sum::<usize>()
    }
}
