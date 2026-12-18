/// The submenu that is open: the item it belongs to, and its item selected with the keyboard.
pub(in crate::base::ui::context_menu) struct Open {
    pub(in crate::base::ui::context_menu) index: usize,
    pub(in crate::base::ui::context_menu) selected: Option<usize>,
}
