use gpui::prelude::*;
use gpui::{Context, DismissEvent, Entity, Focusable, Pixels, Point, Window, px};

use super::rows_view::{INSET, ROW_HEIGHT};
use crate::model::stash::{StashKey, stash_title};
use crate::ui::stash::{
    Apply, Clear, Drop, Menu, Pop, Refresh, ShowContextMenu, ShowFileDiff, StashPanel,
    UnstashAsBranch,
};
use flux_base::context_menu::ContextMenu;
use flux_base::i18n::tr;
use flux_base::icons::IconName;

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
        match key {
            StashKey::Repo(repo) => {
                let open = self.collapsed.contains(&repo);
                self.set_expanded(repo, open, cx)
            }
            StashKey::Stash(..) if click_count == 2 => self.focus_files(window, cx),
            StashKey::Stash(..) => {}
        }
        self.follow_selection(cx);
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
            self.follow_selection(cx);
        }
        let stash = self.selected_stash().map(|(_, stash)| stash);
        let has_stash = stash.is_some();
        let has_files = self.files.read(cx).len() > 0;
        let stashes = !self.rows.is_empty();
        let menu = cx.new(|cx| {
            let menu = ContextMenu::new(window, cx);
            let menu = match &stash {
                Some(stash) => menu.title(stash_title(stash)),
                None => menu,
            };
            menu.entry_if(has_stash, tr("Apply"), Apply)
                .icon(IconName::Check)
                .entry_if(has_stash, tr("Pop"), Pop)
                .icon(IconName::ArrowUpRight)
                .entry_if(has_stash, tr("Unstash as Branch…"), UnstashAsBranch)
                .icon(IconName::Branch)
                .entry_if(has_files, tr("Show Diff"), ShowFileDiff)
                .icon(IconName::Diff)
                .separator()
                .entry_if(has_stash, tr("Drop…"), Drop)
                .icon(IconName::Trash)
                .danger()
                .entry_if(stashes, tr("Clear…"), Clear)
                .danger()
                .separator()
                .entry(tr("Refresh"), Refresh)
                .icon(IconName::Refresh)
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
        let index = self.selected_index().map_or(0., |index| index as f32 + 1.);
        let position = gpui::point(
            bounds.left() + px(INSET),
            bounds.top() + offset.y + px(index * ROW_HEIGHT),
        );
        self.secondary_click(self.selected.clone(), position, window, cx);
    }
}
