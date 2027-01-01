use gpui::prelude::*;
use gpui::{Action, App, Context, DismissEvent, Entity, Focusable, Hsla, Pixels, Point, Window};

use crate::api::LiveRunAction;
use crate::api::SessionRef;
use crate::model::console::{ConsoleRowKind, session_id};
use crate::ui::console::implementations::live_strips::action_icon;
use crate::ui::console::{
    AgentConsole, ArchiveSelected, CloseSelected, DeleteSelectedFolder, LiveRow, Menu,
    MoveToFolder, NewSessionInSelectedFolder, OpenSelected, OpenSelectedInTerminal,
    PressLiveButton, RenameSelected, StopSelected,
};
use crate::{self as agents, AgentStore};
use flux_base::context_menu::ContextMenu;
use flux_base::i18n::{tr, trf};
use flux_base::icons::IconName;
use flux_base::theme::Theme;

/// A menu's title is as wide as its entries at most.
const MENU_TITLE_CHARS: usize = 34;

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
        let actions = match session_id(&item, cx) {
            Some(_) => self.plugin_actions(cx),
            None => Vec::new(),
        };
        let live = match &item {
            SessionRef::Live(session) => self.live_rows(session, &row.kind, cx),
            SessionRef::Saved(_) => Vec::new(),
        };
        window.focus(&self.focus_handle);
        let title = agents::shorten(&row_title(&item, cx), MENU_TITLE_CHARS);
        let muted = Theme::ui(cx).text_muted;
        let menu = cx.new(|cx| {
            let mut menu = ContextMenu::new(window, cx).title(title);
            menu = match ready {
                true => menu.entry_with_icon(tr("Open"), IconName::Chat, muted, OpenSelected),
                false => menu.entry_if(false, tr("Open"), OpenSelected),
            };
            menu = menu.entry_with_icon(tr("Rename…"), IconName::Pencil, muted, RenameSelected);
            menu = match ready {
                true => menu.entry_with_icon(
                    tr("Open in Terminal"),
                    IconName::Terminal,
                    muted,
                    OpenSelectedInTerminal,
                ),
                false => menu.entry_if(false, tr("Open in Terminal"), OpenSelectedInTerminal),
            };
            if is_level_one {
                menu = folder_submenu(menu, self.store.read(cx), &item, muted, cx, MoveToFolder);
            }
            menu = menu.separator();
            if working {
                menu = menu.entry_with_icon(tr("Stop"), IconName::Stop, muted, StopSelected);
            }
            if is_active {
                menu = menu.entry_with_icon(tr("Close"), IconName::Close, muted, CloseSelected);
            }
            menu = match archived {
                true => menu.entry_with_icon(
                    tr("Restore from the Archive"),
                    IconName::Rollback,
                    muted,
                    ArchiveSelected,
                ),
                false => {
                    menu.entry_with_icon(tr("Archive"), IconName::Archive, muted, ArchiveSelected)
                }
            };
            menu = live_entries(menu, live, muted);
            if !actions.is_empty() {
                menu = menu.separator();
                for (label, action) in actions {
                    menu = menu.entry_with_icon(label, IconName::Puzzle, muted, action);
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
        let muted = Theme::ui(cx).text_muted;
        let title = self.selected_row(cx).and_then(|row| match row.kind {
            ConsoleRowKind::Folder { name, .. } => Some(agents::shorten(&name, MENU_TITLE_CHARS)),
            _ => None,
        });
        let menu = cx.new(|cx| {
            let menu = ContextMenu::new(window, cx).title(title.unwrap_or_default());
            let new = tr("New Session in Folder");
            match ready {
                true => {
                    menu.entry_with_icon(new, IconName::Plus, muted, NewSessionInSelectedFolder)
                }
                false => menu.entry_if(false, new, NewSessionInSelectedFolder),
            }
            .entry_with_icon(
                tr("Rename Folder…"),
                IconName::Pencil,
                muted,
                RenameSelected,
            )
            .separator()
            .entry_with_icon(
                tr("Delete Folder"),
                IconName::Trash,
                muted,
                DeleteSelectedFolder,
            )
        });
        self.show_menu(menu, position, window, cx);
    }

    /// The arrow of "New Chat": pick an agent for a new draft session (only the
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
            let mut menu = ContextMenu::new(window, cx).title(tr("New chat"));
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
            menu.separator().entry_with_icon(
                tr("Agents Settings…"),
                IconName::Settings,
                ui.text_muted,
                agents::OpenSettings,
            )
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

/// What the session's agent runs now: the buttons of its strips.
fn live_entries(mut menu: ContextMenu, live: Vec<LiveRow>, color: Hsla) -> ContextMenu {
    for row in live {
        menu = menu.separator();
        let title = agents::shorten(&row.strip.title, MENU_TITLE_CHARS / 2);
        for action in row.strip.actions {
            let label = match action {
                LiveRunAction::Open => trf("Show “{0}”", &[&title]),
                LiveRunAction::TakeOver => tr("Take the Debugging Over").to_string(),
                LiveRunAction::GiveBack => tr("Return the Debugging to the Agent").to_string(),
                LiveRunAction::Stop => trf("Stop “{0}”", &[&title]),
            };
            let run = row.strip.id;
            let press = PressLiveButton { run, action };
            menu = menu.entry_with_icon(label, action_icon(action), color, press);
        }
    }
    menu
}

fn row_title(item: &SessionRef, cx: &App) -> String {
    match item {
        SessionRef::Live(session) if session.read(cx).is_draft() => tr("New chat").to_string(),
        SessionRef::Live(session) => session.read(cx).title().to_string(),
        SessionRef::Saved(saved) => flux_base::markdown::plain_title(&saved.title),
    }
}

/// "Move to Folder": "Now" and the folders, the session's own place checked; nothing while there
/// are no folders. `action` moves it there.
pub fn folder_submenu<A: Action>(
    menu: ContextMenu,
    store: &AgentStore,
    session: &SessionRef,
    color: Hsla,
    cx: &App,
    action: impl Fn(Option<String>) -> A,
) -> ContextMenu {
    let folders = store.folders();
    if folders.is_empty() {
        return menu;
    }
    let current = store.folder_of_ref(session, cx);
    menu.submenu_with_icon(tr("Move to Folder"), IconName::Folder, color, |mut sub| {
        sub = sub.check_entry(tr("Now · no folder"), current.is_none(), action(None));
        for folder in folders {
            let here = current == Some(folder.id.as_str());
            sub = sub.check_entry(folder.name.clone(), here, action(Some(folder.id.clone())));
        }
        sub
    })
}
