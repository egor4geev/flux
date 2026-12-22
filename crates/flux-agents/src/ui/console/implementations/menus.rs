use gpui::prelude::*;
use gpui::{Context, DismissEvent, Entity, Focusable, Pixels, Point, Window};

use crate::api::SessionRef;
use crate::model::console::{ConsoleRowKind, session_id};
use crate::ui::console::{
    AgentConsole, ArchiveSelected, CloseSelected, DeleteSelectedFolder, Menu, MoveToFolder,
    NewSessionInSelectedFolder, OpenSelected, OpenSelectedInTerminal, RenameSelected, StopSelected,
};
use crate::{self as agents};
use flux_base::context_menu::ContextMenu;
use flux_base::i18n::{tr, trf};
use flux_base::theme::Theme;

impl AgentConsole {
    /// Context menu for a selected session or subagent row.
    pub(in crate::ui::console) fn open_row_menu(
        &mut self,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(row) = self.selected_row(cx) else {
            return;
        };
        let Some(item) = row.item.clone() else {
            return;
        };
        let is_level_one = matches!(row.kind, ConsoleRowKind::Session { .. });
        let is_active = match &row.kind {
            ConsoleRowKind::Session { is_active, .. }
            | ConsoleRowKind::Subagent { is_active, .. } => *is_active,
            _ => false,
        };
        let store = self.store.read(cx);
        let ready = store.is_ready(cx);
        let (working, archived) = match &item {
            SessionRef::Live(session) => (session.read(cx).model().is_working(), false),
            SessionRef::Saved(saved) => (false, store.is_archived(&saved.id)),
        };
        let folders: Vec<(String, String)> = if is_level_one {
            store
                .folders()
                .iter()
                .map(|f| (f.id.clone(), f.name.clone()))
                .collect()
        } else {
            Vec::new()
        };
        let current_folder = if is_level_one {
            store.folder_of_ref(&item, cx).map(str::to_string)
        } else {
            None
        };
        let actions = match session_id(&item, cx) {
            Some(_) => self.plugin_actions(cx),
            None => Vec::new(),
        };
        window.focus(&self.focus_handle);
        let menu = cx.new(|cx| {
            let mut menu = ContextMenu::new(window, cx)
                .entry_if(ready, tr("Open"), OpenSelected)
                .entry(tr("Rename…"), RenameSelected)
                .entry_if(ready, tr("Open in Terminal"), OpenSelectedInTerminal);
            if is_level_one && (!folders.is_empty() || current_folder.is_some()) {
                menu = menu.submenu(tr("Move to Folder"), |mut sub| {
                    for (fid, fname) in &folders {
                        let checked = current_folder.as_deref() == Some(fid.as_str());
                        sub = sub.check_entry(
                            fname.clone(),
                            checked,
                            MoveToFolder(Some(fid.clone())),
                        );
                    }
                    if current_folder.is_some() {
                        sub = sub
                            .separator()
                            .entry(tr("Remove from Folder"), MoveToFolder(None));
                    }
                    sub
                });
            }
            menu = menu
                .separator()
                .entry_if(working, tr("Stop"), StopSelected)
                .entry_if(is_active, tr("Close"), CloseSelected)
                .entry(
                    if archived {
                        tr("Restore from the Archive")
                    } else {
                        tr("Archive")
                    },
                    ArchiveSelected,
                );
            if !actions.is_empty() {
                menu = menu.separator();
                for (label, action) in actions {
                    menu = menu.entry(label, action);
                }
            }
            menu
        });
        self.show_menu(menu, position, window, cx);
    }

    /// Context menu for a selected folder row.
    pub(in crate::ui::console) fn open_folder_menu(
        &mut self,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let ready = self.store.read(cx).is_ready(cx);
        window.focus(&self.focus_handle);
        let menu = cx.new(|cx| {
            ContextMenu::new(window, cx)
                .entry_if(
                    ready,
                    tr("New Session in Folder"),
                    NewSessionInSelectedFolder,
                )
                .entry(tr("Rename Folder…"), RenameSelected)
                .separator()
                .entry(tr("Delete Folder"), DeleteSelectedFolder)
        });
        self.show_menu(menu, position, window, cx);
    }

    /// Dropdown arrow on "+ New ▾" in the header: pick an agent for a new draft session (only the
    /// connected ones: a new session of another can't start).
    pub(in crate::ui::console) fn open_new_agent_menu(
        &mut self,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let factories = crate::connected_factories(cx);
        let default_id = flux_base::agent_registry::default_factory(cx)
            .descriptor()
            .id
            .clone();
        window.focus(&self.focus_handle);
        let menu = cx.new(|cx| {
            let ui = Theme::ui(cx);
            let mut menu = ContextMenu::new(window, cx);
            for factory in &factories {
                let desc = factory.descriptor();
                let is_default = desc.id == default_id;
                let label = if is_default {
                    trf("{0} (default)", &[&desc.name])
                } else {
                    desc.name.clone()
                };
                menu = menu.entry_with_icon(
                    label,
                    flux_base::icons::agent_icon_name(&desc.icon),
                    flux_base::icons::agent_brand_color(desc, ui),
                    agents::NewSessionWithAgent(desc.id.as_str().to_string()),
                );
            }
            menu.separator()
                .entry(tr("Agents Settings…"), agents::OpenSettings)
        });
        self.show_menu(menu, position, window, cx);
    }

    pub(in crate::ui::console) fn show_menu(
        &mut self,
        menu: Entity<ContextMenu>,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let focus = menu.focus_handle(cx);
        let subscriptions = [
            cx.subscribe_in(&menu, window, |this, menu, _: &DismissEvent, window, cx| {
                this.close_menu(menu, window, cx)
            }),
            cx.on_focus_out(&focus, window, {
                let menu = menu.clone();
                move |this, _, window, cx| this.close_menu(&menu, window, cx)
            }),
        ];
        window.focus(&focus);
        self.menu = Some(Menu {
            menu,
            position,
            _subscriptions: subscriptions,
        });
        cx.notify();
    }

    pub(in crate::ui::console) fn close_menu(
        &mut self,
        menu: &Entity<ContextMenu>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.menu.as_ref().is_none_or(|open| open.menu != *menu) {
            return;
        }
        let had_focus = menu.focus_handle(cx).contains_focused(window, cx);
        self.menu = None;
        if had_focus {
            window.focus(&self.focus_handle);
        }
        cx.notify();
    }
}
