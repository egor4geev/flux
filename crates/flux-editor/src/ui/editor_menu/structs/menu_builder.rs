use crate::Editor;
use flux_base::context_menu::ContextMenu;
use gpui::{Context, Entity, Window};

/// The frame builds a menu using facts from the editor at the time of the click.
pub(in crate::ui::editor_menu) struct MenuBuilder {
    pub(in crate::ui::editor_menu) build:
        fn(&Editor, &mut Window, &mut Context<Editor>) -> Entity<ContextMenu>,
}
