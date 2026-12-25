//! The keys of the popup: moving over its rows, opening and closing them, the star.

use gpui::{Context, DismissEvent, ScrollStrategy, Window};

use crate::model::branches::popup::{NodeKey, Row, RowKind};
use crate::ui::branches::popup::BranchesPopup;

/// How many rows Page Up and Page Down move by.
const PAGE_ROWS: usize = 12;

impl BranchesPopup {
    pub(in crate::ui::branches::popup) fn select(&mut self, index: usize, cx: &mut Context<Self>) {
        if self.rows.is_empty() {
            return;
        }
        let index = index.min(self.rows.len() - 1);
        let strategy = if index < self.selected {
            ScrollStrategy::Top
        } else {
            ScrollStrategy::Bottom
        };
        self.selected = index;
        self.scroll.scroll_to_item(index, strategy);
        cx.notify();
    }

    /// The next selectable row in a direction, wrapping around; `page` rows at once.
    pub(in crate::ui::branches::popup) fn step(
        &mut self,
        forward: bool,
        page: bool,
        cx: &mut Context<Self>,
    ) {
        if let Some(submenu) = &mut self.submenu {
            let enabled: Vec<usize> = submenu.enabled().collect();
            if enabled.is_empty() {
                return;
            }
            let at = submenu
                .selected
                .and_then(|selected| enabled.iter().position(|index| *index == selected));
            let next = match (at, forward) {
                (None, true) => 0,
                (None, false) => enabled.len() - 1,
                (Some(at), true) => (at + 1) % enabled.len(),
                (Some(at), false) => (at + enabled.len() - 1) % enabled.len(),
            };
            submenu.selected = Some(enabled[next]);
            submenu.scroll.scroll_to_item(enabled[next]);
            return cx.notify();
        }
        let selectable: Vec<usize> = (0..self.rows.len())
            .filter(|&index| self.rows[index].selectable())
            .collect();
        if selectable.is_empty() {
            return;
        }
        let at = selectable
            .iter()
            .position(|index| *index == self.selected)
            .unwrap_or(0);
        let next = if page {
            let jump = PAGE_ROWS;
            if forward {
                (at + jump).min(selectable.len() - 1)
            } else {
                at.saturating_sub(jump)
            }
        } else if forward {
            (at + 1) % selectable.len()
        } else {
            (at + selectable.len() - 1) % selectable.len()
        };
        self.select(selectable[next], cx);
    }

    pub(in crate::ui::branches::popup) fn set_expanded(
        &mut self,
        key: NodeKey,
        expanded: bool,
        cx: &mut Context<Self>,
    ) {
        self.disclosure.toggled(key.clone(), expanded);
        if expanded == key.expanded_by_default() {
            self.toggled.remove(&key);
        } else {
            self.toggled.insert(key);
        }
        self.rebuild(cx);
    }

    /// →: a branch's actions; a closed node opens.
    pub(in crate::ui::branches::popup) fn expand(&mut self, cx: &mut Context<Self>) {
        if self.submenu.is_some() {
            return;
        }
        let Some(row) = self.rows.get(self.selected) else {
            return;
        };
        if row.branch().is_some() {
            return self.show_submenu(self.selected, true, cx);
        }
        if let Some(key) = row.node()
            && !row.expanded
            && self.query.read(cx).is_empty()
        {
            self.set_expanded(key, true, cx);
        }
    }

    /// ←: the submenu closes; an open node closes; inside a node — to the node.
    pub(in crate::ui::branches::popup) fn collapse(&mut self, cx: &mut Context<Self>) {
        if self.submenu.take().is_some() {
            return cx.notify();
        }
        let Some(row) = self.rows.get(self.selected) else {
            return;
        };
        if let Some(key) = row.node()
            && row.expanded
            && self.query.read(cx).is_empty()
        {
            return self.set_expanded(key, false, cx);
        }
        let depth = row.depth;
        if depth == 0 {
            return;
        }
        if let Some(parent) = (0..self.selected)
            .rev()
            .find(|&index| self.rows[index].depth < depth && self.rows[index].node().is_some())
        {
            self.select(parent, cx);
        }
    }

    /// ↵: a submenu item runs; an action runs; a branch shows its actions; a node opens or closes.
    pub(in crate::ui::branches::popup) fn confirm(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(submenu) = &self.submenu {
            if let Some(index) = submenu.selected {
                self.run_item(index, window, cx);
            }
            return;
        }
        let Some(row) = self.rows.get(self.selected).cloned() else {
            // No rows — no repository: ↵ creates one.
            return self.create_repo(cx);
        };
        match &row.kind {
            RowKind::Action(action) => self.run(action.action(), window, cx),
            RowKind::CreateNamed(name) => self.create_named(name.clone(), window, cx),
            RowKind::Branch(_) => self.show_submenu(self.selected, true, cx),
            _ => {
                if let Some(key) = row.node()
                    && self.query.read(cx).is_empty()
                {
                    self.set_expanded(key, !row.expanded, cx);
                }
            }
        }
    }

    /// Space: the selected branch gets or loses its star; on another row, Space types a space.
    pub(in crate::ui::branches::popup) fn toggle_favorite(&mut self, cx: &mut Context<Self>) {
        let branch = self
            .rows
            .get(self.selected)
            .and_then(Row::branch)
            .filter(|_| self.submenu.is_none())
            .cloned();
        let Some(branch) = branch else {
            return cx.propagate();
        };
        self.git.update(cx, |git, cx| {
            git.toggle_favorite(branch.repo, &branch.name, cx)
        });
        self.rebuild(cx);
    }

    /// Esc: first the submenu, then the popup.
    pub(in crate::ui::branches::popup) fn dismiss(&mut self, cx: &mut Context<Self>) {
        if self.submenu.take().is_some() {
            return cx.notify();
        }
        cx.emit(DismissEvent)
    }
}
