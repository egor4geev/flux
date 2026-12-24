use gpui::prelude::*;
use gpui::{Context, DismissEvent, Entity, Focusable, Pixels, Point, Window};

use crate::actions::{EditFilter, SetBranchFilter, SetDateFilter, SetRepo, SetUserFilter};
use crate::log::LogSelection;
use crate::ui::diff_pane::DiffTarget;
use crate::ui::log::view::{FilterKind, FilterMenu, GitLogView, Menu};
use crate::{self as git};
use flux_base::context_menu::ContextMenu;
use flux_base::i18n::{tr, trf};
use flux_base::icons::IconName;
use flux_editor::diff_view::DiffSide;

impl GitLogView {
    /// A filter's menu under it.
    pub(in crate::ui::log::view) fn open_filter_menu(
        &mut self,
        which: FilterMenu,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        window.focus(&self.focus_handle);
        let menu = match which {
            FilterMenu::Repo => self.repo_menu(window, cx),
            FilterMenu::Branch => self.branch_menu(window, cx),
            FilterMenu::User => self.author_menu(window, cx),
            FilterMenu::Date => self.date_menu(window, cx),
            FilterMenu::Paths => return,
        };
        self.show_menu(menu, position, window, cx);
    }

    fn repo_menu(&self, window: &mut Window, cx: &mut Context<Self>) -> Entity<ContextMenu> {
        let git = self.git.read(cx);
        let repos: Vec<String> = (0..git.repos().len())
            .map(|repo| git.repo_name(repo))
            .collect();
        let current = self.repo;
        cx.new(|cx| {
            let menu = ContextMenu::new(window, cx).title(tr("Repository"));
            repos
                .into_iter()
                .enumerate()
                .fold(menu, |menu, (repo, name)| {
                    menu.check_entry(name, repo == current, SetRepo { repo })
                })
        })
    }

    fn branch_menu(&self, window: &mut Window, cx: &mut Context<Self>) -> Entity<ContextMenu> {
        let refs = self.git.read(cx).refs(self.repo);
        let chosen = self.filter.revs.first().cloned();
        cx.new(|cx| {
            let set = |branch: Option<&str>| SetBranchFilter {
                branch: branch.map(str::to_string),
            };
            let on = |name: &str| chosen.as_deref() == Some(name);
            let menu = ContextMenu::new(window, cx)
                .title(tr("Branches"))
                .check_entry(tr("All"), chosen.is_none(), set(None))
                .check_entry("HEAD", on("HEAD"), set(Some("HEAD")))
                .separator();
            let branches = refs.local.iter().chain(&refs.remote);
            branches.fold(menu, |menu, branch| {
                let name = branch.name.as_str();
                menu.check_entry(name.to_string(), on(name), set(Some(name)))
            })
        })
    }

    fn author_menu(&self, window: &mut Window, cx: &mut Context<Self>) -> Entity<ContextMenu> {
        let authors = self.frequent_authors();
        let me = self.me.clone();
        let chosen = self.filter.authors.clone();
        cx.new(|cx| {
            let set = |user: Option<&String>| SetUserFilter {
                user: user.cloned(),
            };
            let on = |name: &String| chosen.as_slice() == std::slice::from_ref(name);
            let menu = ContextMenu::new(window, cx).title(tr("User")).check_entry(
                tr("All"),
                chosen.is_empty(),
                set(None),
            );
            let menu = match &me {
                Some(me) => menu.check_entry(trf("me ({0})", &[me]), on(me), set(Some(me))),
                None => menu,
            };
            let others = authors.iter().filter(|author| me.as_ref() != Some(author));
            others
                .fold(menu, |menu, author| {
                    menu.check_entry(author.clone(), on(author), set(Some(author)))
                })
                .separator()
                .entry(
                    tr("Select…"),
                    EditFilter {
                        kind: FilterKind::User,
                    },
                )
        })
    }

    fn date_menu(&self, window: &mut Window, cx: &mut Context<Self>) -> Entity<ContextMenu> {
        let any = self.filter.since.is_none();
        cx.new(|cx| {
            ContextMenu::new(window, cx)
                .title(tr("Date"))
                .check_entry(tr("All"), any, SetDateFilter { days: None })
                .entry(tr("Last 24 hours"), SetDateFilter { days: Some(1) })
                .entry(tr("Last 7 days"), SetDateFilter { days: Some(7) })
                .entry(tr("Last 30 days"), SetDateFilter { days: Some(30) })
                .separator()
                .entry(
                    tr("Select…"),
                    EditFilter {
                        kind: FilterKind::Since,
                    },
                )
        })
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
        let target = self.history_target(cx);
        let menu = cx.new(|cx| {
            let menu = ContextMenu::new(window, cx);
            let menu = match target {
                Some(target) => history_entries(menu, target, &selection),
                None => menu,
            };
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

/// What a file's history adds to the menu of its commits: the diffs of the file, the commit in the log.
fn history_entries(menu: ContextMenu, target: DiffTarget, selection: &LogSelection) -> ContextMenu {
    let DiffTarget {
        repo,
        path,
        left,
        right,
    } = target;
    let one = selection.commits.len() == 1;
    let oid = selection.commits[0].oid.clone();
    let local = path.exists();
    menu.entry_if(
        one,
        tr("Show Diff"),
        git::OpenCompareDiff {
            repo,
            path: path.clone(),
            left,
            right: right.clone(),
        },
    )
    .icon(IconName::Diff)
    .entry_if(
        one && local,
        tr("Compare File with Local"),
        git::OpenCompareDiff {
            repo,
            path,
            left: right,
            right: DiffSide::WorkingCopy,
        },
    )
    .entry_if(
        one,
        tr("Show in Git Log"),
        git::ShowCommitInLog { repo, oid },
    )
    .icon(IconName::GitLog)
    .separator()
}
