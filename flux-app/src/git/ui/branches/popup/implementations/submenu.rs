use crate::git::ui::branches::popup::Submenu;

impl Submenu {
    pub(in crate::git::ui::branches::popup) fn enabled(&self) -> impl Iterator<Item = usize> + '_ {
        self.items
            .iter()
            .enumerate()
            .filter(|(_, item)| item.is_some())
            .map(|(index, _)| index)
    }
}
