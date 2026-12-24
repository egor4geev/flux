//! The menu of a file's tab.

use std::path::{Path, PathBuf};

use gpui::prelude::*;
use gpui::{App, Context, Entity, Pixels, Point, Window};

use crate::base::context_menu::ContextMenu;
use crate::base::icons::IconName;
use crate::base::theme::Theme;
use crate::editor::Editor;
use crate::frame::editor_menu::{CopyAbsolutePath, CopyFileName, CopyPathFromRoot, RevealInFinder};
use crate::i18n::{tr, trf};
use crate::workspace::Workspace;
use crate::workspace::areas::{ShowInProjectTree, closing_entries, placing_entries};

/// The entries about a tab's file: its path, the tree, the Finder.
fn file_entries(menu: ContextMenu, in_tree: bool) -> ContextMenu {
    menu.separator()
        .icon_submenu(tr("Copy Path/Reference"), IconName::Copy, |copy| {
            copy.entry(tr("Absolute Path"), CopyAbsolutePath)
                .entry(tr("Path From Project Root"), CopyPathFromRoot)
                .entry(tr("File Name"), CopyFileName)
        })
        .entry_if(in_tree, tr("Show in Project Tree"), ShowInProjectTree)
        .icon(IconName::Project)
        .entry(tr("Reveal in Finder"), RevealInFinder)
        .icon(IconName::FolderOpen)
}

/// "Send to Claude", or the way to connect an agent.
fn agent_entry(menu: ContextMenu, path: PathBuf, cx: &App) -> ContextMenu {
    let ui = Theme::ui(cx);
    if !crate::agents::actions::offered(cx) {
        return menu
            .separator()
            .entry(tr("Connect an agent…"), crate::agents::OpenSettings)
            .icon(IconName::Agents);
    }
    let Some(factory) = crate::base::agent_registry::default_enabled_factory(cx) else {
        return menu;
    };
    let desc = factory.descriptor();
    menu.separator().entry_with_icon(
        trf("Send to {0}", &[&desc.name]),
        crate::base::icons::agent_icon_name(&desc.icon),
        crate::base::icons::agent_brand_color(desc, ui),
        crate::agents::actions::SendPathsToClaude(vec![path]),
    )
}

impl Workspace {
    /// The right button on an editor tab: the tab becomes active and its menu opens at the click —
    /// closing, where the tab stands, its file, the agent, the plugins' items (part 8.2).
    pub(in crate::workspace) fn open_tab_menu(
        &mut self,
        editor: &Entity<Editor>,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.activate_editor(editor, window, cx);
        let path = editor.read(cx).document().path().map(Path::to_path_buf);
        let area = self.areas.focused();
        let closable = self.closable();
        let pinned = self.is_pinned(editor.entity_id());
        let in_tree = self.tree_panel().is_some();
        let plugins = self.plugins.clone();
        let menu = cx.new(|cx| {
            let menu = closing_entries(ContextMenu::new(window, cx), &closable);
            let menu = placing_entries(menu, pinned, area);
            let target = crate::plugins::menus::MenuTarget {
                location: flux_plugin::manifest::MenuLocation::Tab,
                selection: false,
                paths: path.iter().cloned().collect(),
            };
            let menu = match path {
                Some(path) => agent_entry(file_entries(menu, in_tree), path, cx),
                None => menu,
            };
            crate::plugins::menus::append(menu, &plugins, &target, cx)
        });
        self.show_menu(menu, position, window, cx);
    }
}
