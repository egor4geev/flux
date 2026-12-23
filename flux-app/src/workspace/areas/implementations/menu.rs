use gpui::{Context, EntityId, Pixels, Point, Window, prelude::*};

use crate::base::context_menu::ContextMenu;
use crate::i18n::tr;
use crate::workspace::areas::TabArea;
use crate::workspace::areas::implementations::commands::{
    CloseAllTabs, CloseOtherTabs, CloseTabsToTheRight, MoveToTheCenter, OpenOnTheLeft,
    OpenOnTheRight,
};
use crate::workspace::{CloseTab, Workspace};

/// The entries of a tab's menu that move it to another area: "Open on the Left", "Open on the
/// Right", "Move to the Center" — those that lead somewhere from `area`.
pub(in crate::workspace) fn area_entries(menu: ContextMenu, area: TabArea) -> ContextMenu {
    let menu = menu.separator();
    let menu = match area {
        TabArea::Left => menu,
        _ => menu.entry(tr("Open on the Left"), OpenOnTheLeft),
    };
    let menu = match area {
        TabArea::Center => menu,
        _ => menu.entry(tr("Move to the Center"), MoveToTheCenter),
    };
    match area {
        TabArea::Right => menu,
        _ => menu.entry(tr("Open on the Right"), OpenOnTheRight),
    }
}

/// The entries that close tabs of the strip: this one of `count`, the others, those after it (it
/// stands at `at`), all.
pub(in crate::workspace) fn closing_entries(
    menu: ContextMenu,
    at: usize,
    count: usize,
) -> ContextMenu {
    menu.entry(tr("Close Tab"), CloseTab)
        .entry_if(count > 1, tr("Close Others"), CloseOtherTabs)
        .entry_if(
            at + 1 < count,
            tr("Close Tabs to the Right"),
            CloseTabsToTheRight,
        )
        .entry(tr("Close All Tabs"), CloseAllTabs)
}

impl Workspace {
    /// The right button on a tab without entries of its own (a diff, a picture, a terminal…): the
    /// tab becomes active; the menu closes tabs and moves this one.
    pub(in crate::workspace) fn open_item_menu(
        &mut self,
        id: EntityId,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(index) = self.index_of_item(id) else {
            return;
        };
        self.activate(index, window, cx);
        let area = self.areas.focused();
        let (at, count) = self.place_in_strip();
        let menu = cx.new(|cx| {
            let menu = closing_entries(ContextMenu::new(window, cx), at, count);
            area_entries(menu, area)
        });
        self.show_menu(menu, position, window, cx);
    }

    /// The active tab's place in its strip, and how many tabs the strip has.
    pub(in crate::workspace) fn place_in_strip(&self) -> (usize, usize) {
        let strip = self.focused_strip();
        let at = strip.iter().position(|index| *index == self.active);
        (at.unwrap_or(0), strip.len())
    }
}
