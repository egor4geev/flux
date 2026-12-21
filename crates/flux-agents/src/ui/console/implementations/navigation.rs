use gpui::{Context, Focusable, Window};

use crate::model::console::{NavOutcome, step_left, step_right};
use crate::ui::console::{AgentConsole, CollapseOrParent, ExpandOrChild};

impl AgentConsole {
    pub(in crate::ui::console) fn collapse_or_parent(
        &mut self,
        _: &CollapseOrParent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.folder_edit.is_some() || self.filter.focus_handle(cx).is_focused(window) {
            return;
        }
        let Some(selected) = self.selected.clone() else {
            return;
        };
        let rows = self.rows(cx);
        let outcome = step_left(rows.iter().map(|r| (&r.key, &r.kind)), &selected);
        self.apply_nav_outcome(outcome, cx);
    }

    pub(in crate::ui::console) fn expand_or_child(
        &mut self,
        _: &ExpandOrChild,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.folder_edit.is_some() || self.filter.focus_handle(cx).is_focused(window) {
            return;
        }
        let Some(selected) = self.selected.clone() else {
            return;
        };
        let rows = self.rows(cx);
        let outcome = step_right(rows.iter().map(|r| (&r.key, &r.kind)), &selected);
        self.apply_nav_outcome(outcome, cx);
    }

    fn apply_nav_outcome(&mut self, outcome: NavOutcome, cx: &mut Context<Self>) {
        match outcome {
            NavOutcome::None => {}
            NavOutcome::Select(key) => {
                self.selected = Some(key);
                cx.notify();
            }
            NavOutcome::SetFolderCollapsed {
                folder_id,
                collapsed,
            } => {
                self.store.update(cx, |store, cx| {
                    store.set_folder_collapsed(&folder_id, collapsed, cx)
                });
            }
            NavOutcome::SetFolderHistoryOpen { folder_id, open } => {
                if open {
                    self.folder_history_open.insert(folder_id);
                } else {
                    self.folder_history_open.remove(&folder_id);
                }
                cx.notify();
            }
            NavOutcome::SetSubagentsCollapsed {
                parent_key,
                collapsed,
            } => {
                if collapsed {
                    self.collapsed_parents.insert(parent_key);
                } else {
                    self.collapsed_parents.remove(&parent_key);
                }
                cx.notify();
            }
        }
    }
}
