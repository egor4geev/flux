use flux_base::context_menu::ContextMenu;
use gpui::{App, EntityId};
use std::path::Path;

/// Append items for this file and selection using a weak handle to their provider.
pub(in crate::ui::editor_menu) type AppendItems =
    dyn Fn(ContextMenu, Option<&Path>, bool, &App) -> ContextMenu;

pub struct PluginMenu {
    pub(in crate::ui::editor_menu) owner: EntityId,
    pub(in crate::ui::editor_menu) append: Box<AppendItems>,
}
