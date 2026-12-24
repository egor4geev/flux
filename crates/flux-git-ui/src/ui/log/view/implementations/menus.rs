use gpui::prelude::*;
use gpui::{Context, DismissEvent, Entity, Focusable, Pixels, Point, Window};

use crate::actions::{EditFilter, SetBranchFilter, SetDateFilter, SetRepo, SetUserFilter};
use crate::ui::log::view::{FilterKind, FilterMenu, GitLogView, Menu};
use flux_base::context_menu::ContextMenu;
use flux_base::i18n::{tr, trf};

impl GitLogView {
    /// A filter's menu under its chip.
    pub(in crate::ui::log::view) fn open_filter_menu(
        &mut self,
        which: FilterMenu,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let refs = self.git.read(cx).refs(self.repo);
        let authors = self.frequent_authors();
        let me = self.me.clone();
        let repos: Vec<String> = (0..self.git.read(cx).repos().len())
            .map(|repo| self.git.read(cx).repo_name(repo))
            .collect();
        window.focus(&self.focus_handle);
        let menu = cx.new(|cx| {
            let menu = ContextMenu::new(window, cx);
            match which {
                FilterMenu::Repo => repos.iter().enumerate().fold(menu, |menu, (repo, name)| {
                    menu.entry(name.clone(), SetRepo { repo })
                }),
                FilterMenu::Branch => {
                    let mut menu = menu
                        .entry(tr("All"), SetBranchFilter { branch: None })
                        .entry(
                            "HEAD",
                            SetBranchFilter {
                                branch: Some("HEAD".into()),
                            },
                        )
                        .separator();
                    for branch in refs.local.iter().chain(&refs.remote) {
                        menu = menu.entry(
                            branch.name.clone(),
                            SetBranchFilter {
                                branch: Some(branch.name.clone()),
                            },
                        );
                    }
                    menu
                }
                FilterMenu::User => {
                    let mut menu = menu.entry(tr("All"), SetUserFilter { user: None });
                    if let Some(me) = &me {
                        menu = menu.entry(
                            trf("me ({0})", &[me]),
                            SetUserFilter {
                                user: Some(me.clone()),
                            },
                        );
                    }
                    menu = menu.separator();
                    for author in authors {
                        menu = menu.entry(author.clone(), SetUserFilter { user: Some(author) });
                    }
                    menu.separator().entry(
                        tr("Select…"),
                        EditFilter {
                            kind: FilterKind::User,
                        },
                    )
                }
                FilterMenu::Date => menu
                    .entry(tr("All"), SetDateFilter { days: None })
                    .entry(tr("Last 24 hours"), SetDateFilter { days: Some(1) })
                    .entry(tr("Last 7 days"), SetDateFilter { days: Some(7) })
                    .entry(tr("Last 30 days"), SetDateFilter { days: Some(30) })
                    .separator()
                    .entry(
                        tr("Select…"),
                        EditFilter {
                            kind: FilterKind::Since,
                        },
                    ),
            }
        });
        self.show_menu(menu, position, window, cx);
    }

    pub(in crate::ui::log::view) fn secondary_click(
        &mut self,
        index: usize,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        window.focus(&self.focus_handle);
        if !self.selected.contains(&index) {
            self.selected.clear();
            self.selected.insert(index);
            self.cursor = Some(index);
            self.anchor = Some(index);
            self.selection_changed(cx);
        }
        let Some(selection) = self.selection() else {
            return;
        };
        let git = self.git.clone();
        let menu = cx.new(|cx| {
            let menu = ContextMenu::new(window, cx);
            crate::log_actions::commit_menu(menu, &selection, git.read(cx))
        });
        self.show_menu(menu, position, window, cx);
    }

    pub(in crate::ui::log::view) fn show_menu(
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

    pub(in crate::ui::log::view) fn close_menu(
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
