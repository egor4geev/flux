use crate::base::context_menu::ContextMenu;
use crate::editor::{Editor, editor_menu::PluginMenu};
use gpui::{App, EntityId};
use std::path::Path;

impl Editor {
    pub fn set_plugin_menu(
        &mut self,
        owner: EntityId,
        append: impl Fn(ContextMenu, Option<&Path>, bool, &App) -> ContextMenu + 'static,
    ) {
        self.plugins = Some(PluginMenu {
            owner,
            append: Box::new(append),
        });
    }

    pub(crate) fn link_store(&self) -> Option<EntityId> {
        self.plugins.as_ref().map(|menu| menu.owner)
    }

    pub fn append_plugin_items(&self, menu: ContextMenu, selection: bool, cx: &App) -> ContextMenu {
        match &self.plugins {
            Some(items) => (items.append)(menu, self.document.path(), selection, cx),
            None => menu,
        }
    }
}
