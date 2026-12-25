use gpui::prelude::*;
use gpui::{Context, DismissEvent, Entity, Focusable, Pixels, Point, Window};

use crate::log_actions::OpenCommitFile;
use crate::ui::changed_files::{ChangedFiles, Menu};
use crate::{self as git};
use flux_base::context_menu::ContextMenu;
use flux_base::i18n::tr;
use flux_base::icons::IconName;
use flux_editor::diff_view::DiffSide;

impl ChangedFiles {
    pub(in crate::ui::changed_files) fn secondary_click(
        &mut self,
        at: usize,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        window.focus(&self.focus_handle);
        self.choose(at, cx);
        let Some(file) = self.chosen().cloned() else {
            return;
        };
        let Some(path) = self.absolute(&file, cx) else {
            return;
        };
        let repo = self.repo;
        let exists = path.exists();
        let name = file.change.path.rsplit('/').next().unwrap_or_default();
        let title = name.to_string();
        let menu = cx.new(|cx| {
            ContextMenu::new(window, cx)
                .title(title)
                .entry(
                    tr("Show Diff"),
                    git::OpenCompareDiff {
                        repo,
                        path: path.clone(),
                        left: file.left.clone(),
                        right: file.right.clone(),
                    },
                )
                .icon(IconName::Diff)
                .entry_if(
                    exists && file.right != DiffSide::WorkingCopy,
                    tr("Compare with Local"),
                    git::OpenCompareDiff {
                        repo,
                        path: path.clone(),
                        left: file.right.clone(),
                        right: DiffSide::WorkingCopy,
                    },
                )
                .entry_if(
                    exists,
                    tr("Jump to Source"),
                    OpenCommitFile { path: path.clone() },
                )
                .icon(IconName::ArrowUpRight)
                .separator()
                .entry(tr("Show History"), git::ShowHistory { path, lines: None })
                .icon(IconName::History)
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
            window.focus(&self.focus_handle);
        }
        cx.notify();
    }
}
