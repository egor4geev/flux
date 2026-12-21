use crate::ui::editor_menu::OpenMenu;

/// The open menu of an editor (`Editor::menu`).
#[derive(Default)]
pub struct MenuState {
    pub(in crate::ui::editor_menu) open: Option<OpenMenu>,
}
