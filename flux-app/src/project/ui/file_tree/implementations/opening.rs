//! Opening the selected file: in the active area of tabs, or in the one on the left or the right.

use flux_fs::EntryKind;
use gpui::prelude::*;
use gpui::{Context, InteractiveElement, Window};

use crate::base::context_menu::ContextMenu;
use crate::i18n::tr;
use crate::project::actions::OpenInArea;
use crate::project::api::TabArea;

use crate::project::ui::file_tree::{
    FileTreePanel, NewFile, NewFolder, Open, OpenKeepFocus, OpenLeft, OpenRight,
};

impl FileTreePanel {
    /// The project's folder has been read and there is nothing in it.
    pub(crate) fn is_empty_project(&self) -> bool {
        self.rows.is_empty() && self.reads.is_empty() && self.edit.is_none()
    }

    /// A field for the name of a new file, at the selected folder.
    pub(crate) fn new_file(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.new_entry(EntryKind::File, window, cx);
    }

    /// The keys and commands that open the selected row; a folder has no tab to put in an area.
    pub(in crate::project::ui::file_tree) fn opening_actions<
        E: InteractiveElement + FluentBuilder,
    >(
        &self,
        panel: E,
        cx: &Context<Self>,
    ) -> E {
        let file = self.selected.as_ref();
        let file = file.is_some_and(|path| !self.tree.is_dir(path));
        panel
            .on_action(cx.listener(|this, _: &Open, _, cx| {
                if let Some(path) = this.selected.clone() {
                    this.activate(path, true, cx)
                }
            }))
            .on_action(cx.listener(|this, _: &OpenKeepFocus, _, cx| {
                if let Some(path) = this.selected.clone() {
                    this.activate(path, false, cx)
                }
            }))
            .when(file, |panel| {
                panel
                    .on_action(cx.listener(|this, _: &OpenLeft, window, cx| {
                        this.open_in_area(TabArea::Left, window, cx)
                    }))
                    .on_action(cx.listener(|this, _: &OpenRight, window, cx| {
                        this.open_in_area(TabArea::Right, window, cx)
                    }))
            })
    }

    /// The window opens the selected file in an area of tabs.
    fn open_in_area(&self, area: TabArea, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(path) = self.selected.clone() {
            window.dispatch_action(Box::new(OpenInArea { path, area }), cx)
        }
    }
}

/// The first entries of the tree's menu: opening the row beside what is open, if it is a `file`,
/// and new entries.
pub(in crate::project::ui::file_tree) fn first_entries(
    menu: ContextMenu,
    file: bool,
) -> ContextMenu {
    let menu = match file {
        true => menu
            .entry(tr("Open on the Left"), OpenLeft)
            .entry(tr("Open on the Right"), OpenRight)
            .separator(),
        false => menu,
    };
    menu.entry(tr("New File"), NewFile)
        .entry(tr("New Folder"), NewFolder)
        .separator()
}
