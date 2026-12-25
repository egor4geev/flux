//! What a click and ↵ do: an action runs where the popup was called from, a branch shows its own.

use gpui::{Action, ClickEvent, Context, DismissEvent, Window};

use crate as git;
use crate::model::branches::popup::RowKind;
use crate::ui::branches::popup::{BranchesPopup, Side};

impl BranchesPopup {
    /// The project's folder becomes a repository; the popup stays and shows its rows.
    pub(in crate::ui::branches::popup) fn create_repo(&mut self, cx: &mut Context<Self>) {
        self.current_repo = Some(0);
        self.git.update(cx, |git, cx| git.create_repo(cx));
    }

    /// "New Branch 'query'…": the New Branch dialog with the name filled in, from the current
    /// branch of the window's repository.
    pub(in crate::ui::branches::popup) fn create_named(
        &mut self,
        name: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(repo) = self.current_repo else {
            return;
        };
        let git = self.git.read(cx);
        let start = git
            .current_branch(repo)
            .unwrap_or_else(|| "HEAD".to_string());
        self.run(
            Box::new(crate::branch_dialogs::NewBranchNamed { repo, start, name }),
            window,
            cx,
        );
    }

    pub(in crate::ui::branches::popup) fn run_item(
        &mut self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let action = self
            .submenu
            .as_ref()
            .and_then(|submenu| submenu.items.get(index))
            .and_then(|item| item.as_ref())
            .map(|item| item.action.boxed_clone());
        if let Some(action) = action {
            self.run(action, window, cx);
        }
    }

    /// Runs an action: the popup closes, focus goes back to where it was, and the action is
    /// dispatched there (the window handles it).
    pub(in crate::ui::branches::popup) fn run(
        &mut self,
        action: Box<dyn Action>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(focus) = &self.previous_focus {
            window.focus(focus);
        }
        cx.emit(DismissEvent);
        window.dispatch_action(action, cx);
    }

    pub(in crate::ui::branches::popup) fn click_row(
        &mut self,
        index: usize,
        event: &ClickEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(row) = self.rows.get(index).cloned() else {
            return;
        };
        if !row.selectable() {
            return;
        }
        self.selected = index;
        match &row.kind {
            RowKind::Action(action) => self.run(action.action(), window, cx),
            RowKind::CreateNamed(name) => self.create_named(name.clone(), window, cx),
            RowKind::Branch(branch) => {
                // A double click checks the branch out, as JetBrains' popup does.
                if event.click_count() >= 2 && !branch.current {
                    let action = git::CheckoutRef {
                        repo: branch.repo,
                        name: branch.name.clone(),
                        kind: branch.kind,
                    };
                    return self.run(Box::new(action), window, cx);
                }
                // A click shows the actions at once (hovering does it after a pause); a click on
                // the branch whose actions are open keeps them.
                self.hover_task = None;
                if self
                    .submenu
                    .as_ref()
                    .is_some_and(|submenu| submenu.row == index)
                {
                    return;
                }
                if self.side(window) == Side::Over {
                    // The submenu takes the popup's place: the second click must find the branch.
                    self.show_submenu_after_click(index, cx);
                } else {
                    self.show_submenu(index, false, cx);
                }
            }
            _ => {
                self.submenu = None;
                if let Some(key) = row.node()
                    && self.query.read(cx).is_empty()
                {
                    self.set_expanded(key, !row.expanded, cx);
                }
                cx.notify();
            }
        }
    }
}
