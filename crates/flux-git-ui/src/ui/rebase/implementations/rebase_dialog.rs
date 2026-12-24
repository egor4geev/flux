use flux_core::Rope;
use flux_git::RebaseAction;
use gpui::prelude::*;
use gpui::{
    App, Context, DismissEvent, Entity, EventEmitter, FocusHandle, Focusable, ScrollHandle, Window,
};

use crate::GitStore;
use crate::model::rebase::{
    Loaded, Rewrite, move_row_to, move_rows, plan_of, problem, run_of, set_action,
};
use crate::ui::rebase::{RebaseDialog, rewrite};
use flux_base::i18n::tr;
use flux_editor::rename::difference;
use flux_editor::{Editor, EditorEvent};

// --- The interactive rebase dialog ---

impl EventEmitter<DismissEvent> for RebaseDialog {}

// The list shows the oldest commit first, as they will be replayed (and as a squash reads: into the one above);
// `rows`, `selected`, `cursor` and `drop_at` count from the newest one, as the model does.
impl RebaseDialog {
    pub fn new(
        git: Entity<GitStore>,
        repo: usize,
        branch: String,
        loaded: Loaded,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let message = cx.new(|cx| Editor::message(tr("Commit Message"), window, cx));
        let subscriptions = vec![cx.subscribe(&message, |this, _, event: &EditorEvent, cx| {
            if matches!(event, EditorEvent::Edited) {
                this.store_message(cx);
            }
        })];
        let focus_handle = cx.focus_handle();
        let list_focus = cx.focus_handle();
        let mut subscriptions = subscriptions;
        subscriptions.push(cx.on_focus(&focus_handle, window, |this, window, _| {
            window.focus(&this.list_focus)
        }));
        // At once, also while Flux itself isn't in front (no focus events come then).
        cx.defer_in(window, |this, window, _| window.focus(&this.list_focus));
        let oldest = loaded.rows.len().saturating_sub(1);
        let mut dialog = Self {
            git,
            repo,
            branch,
            onto: loaded.onto,
            onto_name: loaded.onto_name,
            menu: None,
            selected: vec![oldest],
            cursor: oldest,
            anchor: oldest,
            rows: loaded.rows,
            message,
            editing: None,
            drop_at: None,
            focus_handle,
            list_focus,
            scroll: ScrollHandle::new(),
            _subscriptions: subscriptions,
        };
        dialog.load_message(cx);
        dialog
    }

    /// The row whose message the field edits for the selection: a reword, or the holder of a
    /// squash run's message.
    pub(in crate::ui::rebase) fn message_row(&self) -> Option<usize> {
        let &[at] = self.selected.as_slice() else {
            return None;
        };
        let row = self.rows.get(at)?;
        match row.action {
            RebaseAction::Reword => Some(at),
            RebaseAction::Squash | RebaseAction::Fixup => {
                let (_, members) = run_of(&self.rows, at)?;
                members
                    .into_iter()
                    .filter(|&at| self.rows[at].action == RebaseAction::Squash)
                    .min()
            }
            _ => None,
        }
    }

    /// The field's text goes to its row.
    fn store_message(&mut self, cx: &mut Context<Self>) {
        let Some(oid) = &self.editing else {
            return;
        };
        let text = self.message.read(cx).document().text().to_string();
        if let Some(row) = self.rows.iter_mut().find(|row| &row.oid == oid)
            && row.message.as_deref() != Some(text.as_str())
        {
            row.message = Some(text);
            row.edited = true;
            cx.notify();
        }
    }

    /// The field shows the message of the selection's row, if it has one.
    fn load_message(&mut self, cx: &mut Context<Self>) {
        let row = self.message_row();
        let oid = row.map(|at| self.rows[at].oid.clone());
        let text = row
            .and_then(|at| self.rows[at].message.clone())
            .unwrap_or_default();
        self.editing = None;
        self.message.update(cx, |editor, cx| {
            let new = Rope::from_str(&text);
            if let Some((range, text)) = difference(editor.document_mut().text(), &new) {
                editor.replace_ranges(vec![(range, text)], cx);
                editor
                    .document_mut()
                    .set_selection(flux_core::Selection::point(0));
                editor.set_scroll_offset(gpui::point(0., 0.));
                editor.clear_autoscroll();
                cx.notify();
            }
        });
        self.editing = oid;
        cx.notify();
    }

    pub(in crate::ui::rebase) fn select(
        &mut self,
        at: usize,
        extend: bool,
        cx: &mut Context<Self>,
    ) {
        if self.rows.is_empty() {
            return;
        }
        let at = at.min(self.rows.len() - 1);
        self.cursor = at;
        if extend {
            let (from, to) = (self.anchor.min(at), self.anchor.max(at));
            self.selected = (from..=to).collect();
        } else {
            self.anchor = at;
            self.selected = vec![at];
        }
        self.scroll.scroll_to_item(self.rows.len() - 1 - at);
        self.load_message(cx);
    }

    pub(in crate::ui::rebase) fn toggle_selected(&mut self, at: usize, cx: &mut Context<Self>) {
        match self.selected.iter().position(|&s| s == at) {
            Some(pos) if self.selected.len() > 1 => {
                self.selected.remove(pos);
            }
            Some(_) => {}
            None => {
                self.selected.push(at);
                self.selected.sort_unstable();
            }
        }
        self.cursor = at;
        self.anchor = at;
        self.load_message(cx);
    }

    pub(in crate::ui::rebase) fn step(&mut self, down: bool, extend: bool, cx: &mut Context<Self>) {
        let at = if down {
            self.cursor.saturating_sub(1)
        } else {
            (self.cursor + 1).min(self.rows.len().saturating_sub(1))
        };
        self.select(at, extend, cx);
    }

    pub(in crate::ui::rebase) fn set_action(
        &mut self,
        action: RebaseAction,
        cx: &mut Context<Self>,
    ) {
        set_action(&mut self.rows, &self.selected, action);
        self.load_message(cx);
    }

    pub(in crate::ui::rebase) fn move_selected(&mut self, up: bool, cx: &mut Context<Self>) {
        // Up in the list is towards the older ones.
        if let Some(moved) = move_rows(&mut self.rows, &self.selected, !up) {
            let shift = |at: usize| if up { at + 1 } else { at - 1 };
            self.cursor = shift(self.cursor);
            self.anchor = shift(self.anchor);
            self.selected = moved;
            self.scroll
                .scroll_to_item(self.rows.len() - 1 - self.cursor);
            self.load_message(cx);
        }
    }

    pub(in crate::ui::rebase) fn drop_row(&mut self, from: usize, cx: &mut Context<Self>) {
        let Some(to) = self.drop_at.take() else {
            return;
        };
        let at = move_row_to(&mut self.rows, from, to);
        self.select(at, false, cx);
    }

    pub(in crate::ui::rebase) fn start(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if problem(&self.rows).is_some() {
            return;
        }
        let plan = plan_of(&self.rows);
        let count = self.rows.len();
        let Some(oldest) = plan.first().map(|entry| entry.oid.clone()) else {
            return;
        };
        // By name if it was asked so: git's own messages and the reflog say it.
        let onto = self.onto_name.clone().or(self.onto.clone());
        let repo = self.repo;
        let git = self.git.clone();
        cx.emit(DismissEvent);
        rewrite(
            git,
            repo,
            oldest,
            Rewrite::Interactive { count },
            move |repo| flux_git::rebase::interactive_rebase(repo, onto.as_deref(), &plan, true),
            window,
            cx,
        );
    }
}

// The dialog's focus contains the list's and the message field's: moving between them doesn't
// count as leaving the dialog.
impl Focusable for RebaseDialog {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}
