//! The menu of a line of the list: a right click.

use flux_run::TestStatus;
use gpui::prelude::*;
use gpui::{App, Context, DismissEvent, Entity, Focusable, Pixels, Point, Window};

use crate::base::context_menu::ContextMenu;
use crate::base::icons::IconName;
use crate::i18n::tr;
use crate::run::actions::{CopyTestName, DebugTest, GoToTest, RunTest, SendTest};
use crate::run::ui::panel::implementations::choosing::{can_run_one, is_whole_file};
use crate::run::ui::panel::{ListSpot, RowMenu, RunPanel};

impl RunPanel {
    /// The menu of the line the keyboard has just come to.
    pub(in crate::run::ui::panel) fn open_row_menu(
        &mut self,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some((id, spot)) = self.spot() else {
            return;
        };
        // Its commands go to the list.
        window.focus(&self.list_focus);
        let menu = cx.new(|cx| {
            let menu = ContextMenu::new(window, cx);
            self.fill_row_menu(id, &spot, menu, cx)
        });
        self.show_menu(menu, position, window, cx);
    }

    /// Opens a menu of the panel at the pointer, with the keyboard in it.
    pub(in crate::run::ui::panel) fn show_menu(
        &mut self,
        menu: Entity<ContextMenu>,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let focus = menu.focus_handle(cx);
        let subscriptions = [
            cx.subscribe_in(&menu, window, |this, menu, _: &DismissEvent, window, cx| {
                this.close_row_menu(menu, window, cx)
            }),
            cx.on_focus_out(&focus, window, {
                let menu = menu.clone();
                move |this, _, window, cx| this.close_row_menu(&menu, window, cx)
            }),
        ];
        window.focus(&focus);
        self.menu = Some(RowMenu {
            menu,
            position,
            _subscriptions: subscriptions,
        });
        cx.notify();
    }

    /// What can't be done now isn't offered.
    fn fill_row_menu(&self, id: u64, spot: &ListSpot, menu: ContextMenu, cx: &App) -> ContextMenu {
        let Some(tab) = self.tabs.get(id) else {
            return menu;
        };
        let run = |menu: ContextMenu, label| menu.entry(label, RunTest).icon(IconName::Play);
        let copy = |menu: ContextMenu| {
            menu.entry(tr("Copy Name"), CopyTestName)
                .icon(IconName::Copy)
        };
        match spot {
            ListSpot::All if tab.is_active() => menu.entry_if(false, tr("Run All"), RunTest),
            ListSpot::All => run(menu, tr("Run All")),
            ListSpot::Group(_) if can_run_one(tab) => copy(run(menu, tr("Run Test"))),
            ListSpot::Group(_) => copy(menu),
            ListSpot::Test(test) => {
                let status = tab.tests.as_ref().and_then(|tests| tests.status(test));
                let mut menu = menu;
                if can_run_one(tab) && !is_whole_file(test) {
                    menu = run(menu, tr("Run Test"));
                }
                if self.can_debug_one(tab, test, cx) {
                    menu = menu.entry(tr("Debug Test"), DebugTest).icon(IconName::Bug);
                }
                if status == Some(TestStatus::Failed) {
                    menu = menu
                        .entry(tr("Send to Agent"), SendTest)
                        .icon(IconName::Agents);
                }
                copy(
                    menu.entry(tr("Go to Test"), GoToTest)
                        .icon(IconName::ArrowUpRight),
                )
            }
        }
    }

    /// Closes the menu (if it is still the same one); the keyboard returns to the list if the menu
    /// had it.
    fn close_row_menu(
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
            // A program has no list.
            let listed = (self.tabs.active()).is_some_and(|tab| self.lists.contains_key(&tab.id));
            window.focus(match listed {
                true => &self.list_focus,
                false => &self.focus_handle,
            });
        }
        cx.notify();
    }
}
