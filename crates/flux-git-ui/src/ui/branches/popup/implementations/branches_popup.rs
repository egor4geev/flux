use std::collections::HashSet;
use std::rc::Rc;

use gpui::prelude::*;
use gpui::{
    App, Context, DismissEvent, Entity, EventEmitter, FocusHandle, Focusable, Pixels, Point,
    ScrollStrategy, UniformListScrollHandle, Window,
};

use crate::model::branches::popup::{RepoInput, Row, RowKind, build_rows, row_id};
use crate::ui::branches::popup::BranchesPopup;
use crate::{GitEvent, GitStore};
use flux_base::i18n::tr;
use flux_base::input::{InputEvent, TextInput};
use flux_base::notifications::NotificationKind;

impl EventEmitter<DismissEvent> for BranchesPopup {}

impl BranchesPopup {
    /// `anchor` — where the window shows the popup's top left corner ([`super::measures::place`]).
    pub fn new(
        git: Entity<GitStore>,
        current_repo: Option<usize>,
        anchor: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let previous_focus = window.focused(cx);
        let query =
            cx.new(|cx| TextInput::new(tr("Search for branches and actions"), cx).borderless());
        let subscriptions = vec![
            cx.subscribe_in(&query, window, |this, _, event, _, cx| match event {
                InputEvent::Changed => this.query_changed(cx),
            }),
            // Refs come and go (a fetch, a checkout): the rows follow, the selection stays on its
            // row.
            cx.observe(&git, |this, git, cx| {
                // Git is at work again: what failed before is past.
                if git.read(cx).activity().is_some() {
                    this.failure = None;
                }
                this.rebuild(cx)
            }),
            // What fails while the popup is open (its Fetch) is told in it too.
            cx.subscribe(&git, |this, _, event, cx| {
                if let GitEvent::Notify(notification) = event
                    && notification.kind == NotificationKind::Error
                {
                    this.failure = Some(match &notification.body {
                        Some(body) => format!("{}: {body}", notification.title).into(),
                        None => notification.title.clone(),
                    });
                    cx.notify();
                }
            }),
        ];
        git.update(cx, |git, cx| {
            for repo in 0..git.repos().len() {
                git.reload_refs(repo, cx);
            }
        });
        let mut popup = Self {
            git,
            query,
            rows: Vec::new(),
            selected: 0,
            toggled: HashSet::new(),
            disclosure: Default::default(),
            anchor,
            placement: Rc::default(),
            submenu: None,
            failure: None,
            hovered: None,
            hover_task: None,
            scroll: UniformListScrollHandle::new(),
            previous_focus,
            current_repo,
            _subscriptions: subscriptions,
        };
        popup.rebuild(cx);
        popup.select_initial(cx);
        popup
    }

    fn inputs(&self, cx: &App) -> Vec<RepoInput> {
        let git = self.git.read(cx);
        git.repos()
            .iter()
            .enumerate()
            .map(|(repo, entry)| {
                let refs = entry.refs.clone();
                let favorites = refs
                    .local
                    .iter()
                    .chain(&refs.remote)
                    .chain(&refs.tags)
                    .filter(|reference| git.is_favorite(repo, &reference.name))
                    .map(|reference| reference.name.clone())
                    .collect();
                RepoInput {
                    repo,
                    name: git.repo_name(repo),
                    branch: entry.status.branch.label(),
                    unborn: entry.status.branch.oid.is_none() && entry.status.branch.head.is_some(),
                    refs,
                    favorites,
                }
            })
            .collect()
    }

    pub(in crate::ui::branches::popup) fn rebuild(&mut self, cx: &mut Context<Self>) {
        let selected = self.rows.get(self.selected).and_then(row_id);
        let submenu = self
            .submenu
            .as_ref()
            .and_then(|submenu| self.rows.get(submenu.row))
            .and_then(row_id);
        let query = self.query.read(cx).text();
        let inputs = self.inputs(cx);
        self.rows = build_rows(&inputs, &query, &self.toggled);
        // The rows under a node: those after it, deeper than it.
        let rows = &self.rows;
        self.disclosure.rows_changed(|key| {
            let at = rows
                .iter()
                .position(|row| row.node().as_ref() == Some(key))?;
            let node = rows.get(at).filter(|row| row.expanded)?;
            let end = rows[at + 1..]
                .iter()
                .position(|row| row.depth <= node.depth)
                .map_or(rows.len(), |len| at + 1 + len);
            Some(at + 1..end)
        });
        if let Some(selected) = selected
            && let Some(index) = self
                .rows
                .iter()
                .position(|row| row_id(row).as_ref() == Some(&selected))
        {
            self.selected = index;
        }
        // The submenu stays with its branch; a branch that is gone takes its submenu along.
        match submenu.and_then(|id| {
            self.rows
                .iter()
                .position(|row| row_id(row).as_ref() == Some(&id))
        }) {
            Some(row) => {
                if let Some(submenu) = &mut self.submenu {
                    submenu.row = row;
                }
            }
            None => self.submenu = None,
        }
        self.clamp_selection();
        cx.notify();
    }

    fn query_changed(&mut self, cx: &mut Context<Self>) {
        self.submenu = None;
        self.rebuild(cx);
        self.select_initial(cx);
        self.scroll
            .scroll_to_item(self.selected, ScrollStrategy::Top);
        cx.notify();
    }

    /// The row to start from: with a query — the best branch, else "New Branch 'query'…" (actions
    /// are found by name too, but a query is mostly a branch); without one — the first action, as in
    /// JetBrains' popup.
    fn select_initial(&mut self, cx: &App) {
        let first = self.rows.iter().position(Row::selectable).unwrap_or(0);
        let query = self.query.read(cx).text();
        let query = query.trim();
        if query.is_empty() {
            self.selected = first;
            return;
        }
        // The branch named exactly so, else the best one of all the repositories (on a tie, the
        // first one listed).
        let best = self
            .rows
            .iter()
            .enumerate()
            .filter(|(_, row)| row.branch().is_some())
            .max_by_key(|(index, row)| (row.label == query, row.score, std::cmp::Reverse(*index)))
            .map(|(index, _)| index);
        self.selected = best
            .or_else(|| {
                self.rows
                    .iter()
                    .position(|row| matches!(row.kind, RowKind::CreateNamed(_)))
            })
            .unwrap_or(first);
    }

    pub(in crate::ui::branches::popup) fn clamp_selection(&mut self) {
        if self.rows.is_empty() {
            self.selected = 0;
            return;
        }
        self.selected = self.selected.min(self.rows.len() - 1);
        if !self.rows[self.selected].selectable() {
            self.selected = self.rows.iter().position(Row::selectable).unwrap_or(0);
        }
    }
}

impl Focusable for BranchesPopup {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.query.focus_handle(cx)
    }
}
