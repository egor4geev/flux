use crate::frame::model::editor_menu::OpenMenu;

/// The open menu of an editor (`Editor::menu`).
#[derive(Default)]
pub struct MenuState {
    pub(in crate::frame::model::editor_menu) open: Option<OpenMenu>,
}
