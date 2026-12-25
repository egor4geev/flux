use gpui::{Context, EntityId, Pixels, Point, Window, prelude::*};

use crate::base::context_menu::ContextMenu;
use crate::base::icons::IconName;
use crate::i18n::tr;
use crate::workspace::areas::TabArea;
use crate::workspace::areas::implementations::commands::{
    CloseAllTabs, CloseOtherTabs, CloseTabsToTheRight, MoveToTheCenter, OpenOnTheLeft,
    OpenOnTheRight, PinTab, UnpinTab,
};
use crate::workspace::tabs::Closable;
use crate::workspace::{CloseTab, Workspace};

/// The entries of a tab's menu that say where it stands: pinned or not, and the areas it may go to —
/// "Open on the Left", "Move to the Center", "Open on the Right", those that lead somewhere from
/// `area`.
pub(in crate::workspace) fn placing_entries(
    menu: ContextMenu,
    pinned: bool,
    area: TabArea,
) -> ContextMenu {
    let menu = menu.separator();
    let menu = match pinned {
        true => menu.entry(tr("Unpin"), UnpinTab).icon(IconName::StarFilled),
        false => menu.entry(tr("Pin"), PinTab).icon(IconName::Star),
    };
    area_entries(menu, area)
}

/// The entries that move a tab to another area.
pub(in crate::workspace) fn area_entries(menu: ContextMenu, area: TabArea) -> ContextMenu {
    let menu = match area {
        TabArea::Left => menu,
        _ => menu
            .entry(tr("Open on the Left"), OpenOnTheLeft)
            .icon(IconName::ArrowLeft),
    };
    let menu = match area {
        TabArea::Center => menu,
        _ => menu
            .entry(tr("Move to the Center"), MoveToTheCenter)
            .icon(IconName::LayoutEditor),
    };
    match area {
        TabArea::Right => menu,
        _ => menu
            .entry(tr("Open on the Right"), OpenOnTheRight)
            .icon(IconName::ArrowRight),
    }
}

/// The entries that close tabs of the strip: this one, the others, those after it, all. The pinned
/// ones stay, and an entry with nothing to close is unavailable.
pub(in crate::workspace) fn closing_entries(menu: ContextMenu, closable: &Closable) -> ContextMenu {
    menu.entry(tr("Close Tab"), CloseTab)
        .icon(IconName::Close)
        .entry_if(
            !closable.others.is_empty(),
            tr("Close Others"),
            CloseOtherTabs,
        )
        .entry_if(
            !closable.to_the_right.is_empty(),
            tr("Close Tabs to the Right"),
            CloseTabsToTheRight,
        )
        .entry_if(!closable.all.is_empty(), tr("Close All Tabs"), CloseAllTabs)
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
        let closable = self.closable();
        let pinned = self.tabs[index].pinned;
        let menu = cx.new(|cx| {
            let menu = closing_entries(ContextMenu::new(window, cx), &closable);
            placing_entries(menu, pinned, area)
        });
        self.show_menu(menu, position, window, cx);
    }
}
