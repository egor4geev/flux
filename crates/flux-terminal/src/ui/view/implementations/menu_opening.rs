//! The terminal's context menu: a right click, ⇧F10.

use gpui::prelude::*;
use gpui::{Context, DismissEvent, Entity, Focusable, Pixels, Point, Window, point, px};

use crate::actions::{
    Clear, ClosePane, Copy, Interrupt, NewTerminal, Paste, Restart, SelectAll, ShowMenu, SplitDown,
    SplitRight,
};
use crate::model::pane_menu::{PaneCommand, PaneState, commands};
use crate::ui::view::{Menu, TerminalView};
use flux_base::context_menu::ContextMenu;
use flux_base::find_bar;
use flux_base::i18n::{tr, trf};
use flux_base::icons::IconName;

/// `command` as an item of the menu.
fn add(menu: ContextMenu, command: PaneCommand, enabled: bool) -> ContextMenu {
    use PaneCommand as Item;
    match command {
        Item::Separator => menu.separator(),
        Item::Copy => menu
            .entry_if(enabled, tr("Copy"), Copy)
            .icon(IconName::Copy),
        Item::Paste => menu.entry_if(enabled, tr("Paste"), Paste),
        Item::SelectAll => menu.entry(tr("Select All"), SelectAll),
        Item::Find => menu
            .entry(tr("Find in Output"), find_bar::Deploy)
            .icon(IconName::Search),
        Item::Clear => menu.entry(tr("Clear"), Clear).icon(IconName::Trash),
        Item::Interrupt(name) => menu
            .entry(trf("Interrupt “{0}”", &[&name]), Interrupt)
            .icon(IconName::Stop),
        Item::Restart => menu.entry(tr("Restart"), Restart).icon(IconName::Refresh),
        Item::NewTerminal => menu
            .entry(tr("New Terminal"), NewTerminal)
            .icon(IconName::Plus),
        Item::SplitRight => menu
            .entry(tr("Split Right"), SplitRight)
            .icon(IconName::SplitRight),
        Item::SplitDown => menu
            .entry(tr("Split Down"), SplitDown)
            .icon(IconName::SplitDown),
        Item::ClosePane => menu
            .entry(tr("Close Pane"), ClosePane)
            .icon(IconName::Close),
        // The only pane takes its tab along.
        Item::CloseTab => menu.entry(tr("Close Tab"), ClosePane).icon(IconName::Close),
    }
}

impl TerminalView {
    /// ⇧F10: the menu at the cursor of the terminal.
    pub(in crate::ui::view) fn show_menu(
        &mut self,
        _: &ShowMenu,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(layout) = self.layout else {
            return;
        };
        let cursor = layout.cursor_bounds().map(|cursor| cursor.bottom_left());
        let position = cursor.unwrap_or(layout.origin + point(px(0.), layout.line_height));
        self.open_menu(position, window, cx);
    }

    pub(in crate::ui::view) fn open_menu(
        &mut self,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let running = self.terminal.running_process();
        let state = PaneState {
            selection: self.terminal.selection_text().is_some(),
            clipboard: cx
                .read_from_clipboard()
                .and_then(|item| item.text())
                .is_some_and(|text| !text.is_empty()),
            running: running.map(|process| process.name),
            ended: self.exited.is_some(),
            split: self.in_split,
            hosted: self.is_hosted(),
            display: self.terminal.is_display(),
        };
        // The menu's commands go to the terminal, not to its search field.
        window.focus(&self.focus_handle);
        let menu = cx.new(|cx| {
            commands(state)
                .into_iter()
                .fold(ContextMenu::new(window, cx), |menu, (command, enabled)| {
                    add(menu, command, enabled)
                })
        });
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

    /// Closes the menu (if it is still the same one); focus returns to the terminal if the menu had
    /// it.
    fn close_menu(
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
