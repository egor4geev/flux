/// A changed file of the commit window: name, folder, counts, checked.
pub(in crate::welcome::ui::scenes_vcs) struct Change {
    pub(in crate::welcome::ui::scenes_vcs) name: &'static str,
    pub(in crate::welcome::ui::scenes_vcs) folder: &'static str,
    pub(in crate::welcome::ui::scenes_vcs) added: usize,
    pub(in crate::welcome::ui::scenes_vcs) deleted: usize,
    pub(in crate::welcome::ui::scenes_vcs) checked: bool,
}
