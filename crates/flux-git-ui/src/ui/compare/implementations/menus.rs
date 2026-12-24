//! The menus of the window: which branch a side is, what to do with a commit.

use gpui::prelude::*;
use gpui::{Context, DismissEvent, Entity, Focusable, Pixels, Point, Window};

use crate::actions::{CherryPick, CopyRevisionNumber, PickCompared, ShowCommitInLog};
use crate::ui::compare::{CompareDialog, Menu};
use flux_base::context_menu::ContextMenu;
use flux_base::i18n::tr;
use flux_base::icons::IconName;

impl CompareDialog {
    pub(in crate::ui::compare) fn open_side_menu(
        &mut self,
        left: bool,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let refs = self.git.read(cx).refs(self.repo);
        let chosen = if left {
            Some(self.left.clone())
        } else {
            self.right.clone()
        };
        let menu = cx.new(|cx| {
            let entry = |menu: ContextMenu, name: &str| {
                let pick = PickCompared {
                    left,
                    name: Some(name.to_string()),
                };
                menu.check_entry(name.to_string(), chosen.as_deref() == Some(name), pick)
            };
            let menu = ContextMenu::new(window, cx);
            let menu = match left {
                true => menu,
                false => menu
                    .check_entry(
                        tr("Working copy"),
                        chosen.is_none(),
                        PickCompared { left, name: None },
                    )
                    .separator(),
            };
            let menu = refs
                .local
                .iter()
                .fold(menu, |menu, branch| entry(menu, &branch.name));
            let menu = match refs.remote.is_empty() {
                true => menu,
                false => menu.separator(),
            };
            let menu = refs
                .remote
                .iter()
                .fold(menu, |menu, branch| entry(menu, &branch.name));
            let menu = match refs.tags.is_empty() {
                true => menu,
                false => menu.separator(),
            };
            refs.tags
                .iter()
                .fold(menu, |menu, tag| entry(menu, &tag.name))
        });
        self.show_menu(menu, position, window, cx);
    }

    pub(in crate::ui::compare) fn open_commit_menu(
        &mut self,
        row: usize,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.select(Some(row), cx);
        let Some(oid) = self.commit_at(row).map(|commit| commit.oid.clone()) else {
            return;
        };
        let repo = self.repo;
        let menu = cx.new(|cx| {
            ContextMenu::new(window, cx)
                .entry(
                    tr("Show in Git Log"),
                    ShowCommitInLog {
                        repo,
                        oid: oid.clone(),
                    },
                )
                .icon(IconName::GitLog)
                .entry(
                    tr("Copy Revision Number"),
                    CopyRevisionNumber {
                        oids: vec![oid.clone()],
                    },
                )
                .icon(IconName::Copy)
                .separator()
                .entry(
                    tr("Cherry-Pick"),
                    CherryPick {
                        repo,
                        oids: vec![oid],
                    },
                )
        });
        self.show_menu(menu, position, window, cx);
    }

    fn show_menu(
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
            self.focus_list(window, cx);
        }
        cx.notify();
    }
}
