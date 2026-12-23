//! When a branch shows its actions: under a resting pointer, at a click, with the keys.

use std::time::Duration;

use gpui::{App, Context, ScrollHandle, Task, Window};

use crate::model::branches::popup::{Row, RowId, row_id, submenu_items};
use crate::ui::branches::popup::{BranchesPopup, Side, Submenu};

/// The pointer rests on a branch this long before its actions show, as in JetBrains' popup…
const HOVER_OPEN_DELAY: Duration = Duration::from_millis(150);

/// …and this long on another row before an open submenu gives way: the pointer crosses rows on its
/// way into the submenu.
const HOVER_SWITCH_DELAY: Duration = Duration::from_millis(300);

/// A submenu that takes the popup's place waits this long after a click: a second one checks the
/// branch out.
const SECOND_CLICK_DELAY: Duration = Duration::from_millis(250);

impl BranchesPopup {
    pub(in crate::ui::branches::popup) fn current_label(&self, repo: usize, cx: &App) -> String {
        let git = self.git.read(cx);
        git.repos()
            .get(repo)
            .and_then(|entry| entry.status.branch.label())
            .unwrap_or_else(|| "HEAD".to_string())
    }

    /// The pointer came onto a row (`hovered`) or left it. A branch shows its actions after a
    /// short rest, as in JetBrains' popup; with a submenu open, another row takes over only after a
    /// longer one — the pointer may just be crossing it on the way into the submenu.
    pub(in crate::ui::branches::popup) fn hover_row(
        &mut self,
        index: usize,
        hovered: bool,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        let Some(row) = self.rows.get(index) else {
            return;
        };
        let id = row_id(row);
        if !hovered {
            if id.is_some() && self.hovered == id {
                self.hovered = None;
            }
            return;
        }
        if !row.selectable() {
            return;
        }
        self.hovered = id.clone();
        if self
            .submenu
            .as_ref()
            .is_some_and(|submenu| submenu.row == index)
        {
            // Back on the branch whose actions are open: nothing changes.
            self.hover_task = None;
            return;
        }
        let is_branch = row.branch().is_some();
        let delay = if self.submenu.is_some() {
            HOVER_SWITCH_DELAY
        } else {
            // Without a submenu the selection follows the pointer right away.
            self.selected = index;
            cx.notify();
            // Where the submenu takes the popup's place, only a click or a key opens it.
            if !is_branch || self.side(window) == Side::Over {
                self.hover_task = None;
                return;
            }
            HOVER_OPEN_DELAY
        };
        self.hover_task = id.map(|id| Self::rest_on(id, delay, cx));
    }

    /// After `delay` the row the pointer still rests on takes over: a branch shows its actions,
    /// another row closes them.
    fn rest_on(id: RowId, delay: Duration, cx: &mut Context<Self>) -> Task<()> {
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(delay).await;
            this.update(cx, |this, cx| {
                if this.hovered.as_ref() != Some(&id) {
                    return;
                }
                // Found again: the list may have been rebuilt.
                let Some(index) = this.row_index(&id) else {
                    return;
                };
                this.hover_task = None;
                if this.rows[index].branch().is_some() {
                    this.show_submenu(index, false, cx);
                } else {
                    this.submenu = None;
                    this.selected = index;
                    cx.notify();
                }
            })
            .ok();
        })
    }

    /// A click on a branch where its submenu takes the popup's place: it waits for a second click.
    pub(in crate::ui::branches::popup) fn show_submenu_after_click(
        &mut self,
        index: usize,
        cx: &mut Context<Self>,
    ) {
        let Some(id) = self.rows.get(index).and_then(row_id) else {
            return;
        };
        cx.notify();
        self.hover_task = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(SECOND_CLICK_DELAY).await;
            this.update(cx, |this, cx| {
                this.hover_task = None;
                if let Some(index) = this.row_index(&id) {
                    this.show_submenu(index, false, cx);
                }
            })
            .ok();
        }));
    }

    fn row_index(&self, id: &RowId) -> Option<usize> {
        self.rows
            .iter()
            .position(|row| row_id(row).as_ref() == Some(id))
    }

    /// The pointer reached the submenu: a switch it started on the way is called off.
    pub(in crate::ui::branches::popup) fn hover_submenu(&mut self, hovered: bool) {
        if hovered {
            self.hover_task = None;
            self.hovered = None;
        }
    }

    pub(in crate::ui::branches::popup) fn show_submenu(
        &mut self,
        index: usize,
        select_first: bool,
        cx: &mut Context<Self>,
    ) {
        let Some(branch) = self.rows.get(index).and_then(Row::branch) else {
            return;
        };
        let current = self.current_label(branch.repo, cx);
        let items = submenu_items(branch, &current);
        let selected = select_first
            .then(|| items.iter().position(Option::is_some))
            .flatten();
        self.selected = index;
        self.submenu = Some(Submenu {
            row: index,
            items,
            scroll: ScrollHandle::new(),
            selected,
        });
        cx.notify();
    }
}
