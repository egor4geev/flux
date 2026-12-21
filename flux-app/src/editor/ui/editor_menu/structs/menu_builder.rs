use crate::base::context_menu::ContextMenu;
use crate::editor::Editor;
use gpui::{Context, Entity, Window};

/// The frame builds a menu using facts from the editor at the time of the click.
pub(in crate::editor::ui::editor_menu) struct MenuBuilder {
    pub(in crate::editor::ui::editor_menu) build:
        fn(&Editor, &mut Window, &mut Context<Editor>) -> Entity<ContextMenu>,
}
