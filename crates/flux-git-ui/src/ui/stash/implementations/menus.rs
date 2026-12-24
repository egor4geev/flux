use gpui::prelude::*;
use gpui::{Context, DismissEvent, Entity, Focusable, Pixels, Point, Window, px};

use super::rows_view::{INDENT, ROW_HEIGHT, ROW_INSET, ROW_PADDING};
use crate::model::stash::StashKey;
use crate::ui::stash::{
    Apply, CHEVRON_WIDTH, Clear, Drop, Menu, Open, Pop, Refresh, ShowContextMenu, StashPanel,
    UnstashAsBranch,
};
use crate::{self as git};
use flux_base::context_menu::ContextMenu;
use flux_base::i18n::tr;

impl StashPanel {
    pub(in crate::ui::stash) fn click_row(
        &mut self,
        key: StashKey,
        click_count: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        window.focus(&self.focus_handle);
        self.selected = Some(key.clone());
        let row = self.rows.iter().find(|row| row.key == key).cloned();
        match row {
            Some(row) if row.expandable() && click_count == 1 => {
                self.set_expanded(&row.key, !row.expanded, cx)
            }
            Some(_) if click_count == 2 => {
                if let StashKey::File(repo, oid, path) = &key {
                    self.show_diff(*repo, oid, path, window, cx);
                }
            }
            _ => {}
        }
        cx.notify();
    }

    pub(in crate::ui::stash) fn secondary_click(
        &mut self,
        key: Option<StashKey>,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        window.focus(&self.focus_handle);
        if key.is_some() {
            self.selected = key;
        }
        let row = self.selected_row().cloned();
        let has_stash = self.selected_stash().is_some();
        let file = matches!(row.as_ref().map(|row| &row.key), Some(StashKey::File(..)));
        let stashes = !self.rows.is_empty();
        let menu = cx.new(|cx| {
            ContextMenu::new(window, cx)
                .entry_if(file, tr("Show Diff"), Open)
                .separator()
                .entry_if(has_stash, tr("Apply"), Apply)
                .entry_if(has_stash, tr("Pop"), Pop)
                .entry_if(has_stash, tr("Unstash as Branch…"), UnstashAsBranch)
                .separator()
                .entry_if(has_stash, tr("Drop…"), Drop)
                .entry_if(stashes, tr("Clear…"), Clear)
                .separator()
                .entry(tr("Stash Changes…"), git::StashChanges)
                .entry(tr("Refresh"), Refresh)
        });
        self.open_menu(menu, position, window, cx);
        cx.notify();
    }

    pub(in crate::ui::stash) fn open_menu(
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
    }

    /// Closes the menu (if it is still the same one); Esc in it returns focus to the list.
    pub(in crate::ui::stash) fn close_menu(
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

    /// ⇧F10: the menu for the selected row, below it.
    pub(in crate::ui::stash) fn show_context_menu(
        &mut self,
        _: &ShowContextMenu,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (bounds, offset) = {
            let state = self.scroll.0.borrow();
            (state.base_handle.bounds(), state.base_handle.offset())
        };
        let (index, depth) = self
            .selected_index()
            .map(|index| (index as f32 + 1., self.rows[index].depth))
            .unwrap_or((0., 0));
        let position = gpui::point(
            bounds.left() + px(ROW_INSET + ROW_PADDING + depth as f32 * INDENT + CHEVRON_WIDTH),
            bounds.top() + offset.y + px(index * ROW_HEIGHT),
        );
        self.secondary_click(self.selected.clone(), position, window, cx);
    }
}
