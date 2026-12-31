//! The menu of a value: a right click.

use gpui::prelude::*;
use gpui::{Context, DismissEvent, Entity, Focusable, Pixels, Point, Window};

use crate::base::context_menu::ContextMenu;
use crate::base::icons::IconName;
use crate::debug::actions::{CopyName, CopyValue, EditWatch, RemoveWatch, WatchValue};
use crate::debug::ui::panel::{DebugPanel, RowMenu};
use crate::i18n::tr;

impl DebugPanel {
    /// The menu of the row the keyboard has just come to.
    pub(in crate::debug::ui::panel) fn open_row_menu(
        &mut self,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(is_value) = self.at_value(cx, |row| {
            (row.scope.is_none() && row.more.is_none()).then_some(row.variable.is_some())
        }) else {
            return cx.notify();
        };
        let watch = self.watch_here(cx).is_some();
        // Its commands go to the list.
        window.focus(&self.values.focus);
        let menu = cx.new(|cx| {
            let menu = ContextMenu::new(window, cx)
                .entry(tr("Copy Value"), CopyValue)
                .icon(IconName::Copy)
                .entry_if(is_value, tr("Copy Name"), CopyName);
            match watch {
                true => menu
                    .separator()
                    .entry(tr("Edit Expression"), EditWatch)
                    .icon(IconName::Pencil)
                    .entry(tr("Remove"), RemoveWatch)
                    .icon(IconName::Trash),
                false => menu.separator().entry(tr("Add to Watches"), WatchValue),
            }
        });
        let focus = menu.focus_handle(cx);
        let closed = [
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
            _closed: closed,
        });
        cx.notify();
    }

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
            window.focus(&self.values.focus);
        }
        cx.notify();
    }
}
