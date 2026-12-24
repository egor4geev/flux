//! The compared texts: reading them, diffing them in the background.

use std::rc::Rc;
use std::sync::Arc;

use flux_core::Document;
use flux_git::FileStatus;
use gpui::prelude::*;
use gpui::{Context, Task, Window};

use crate::Editor;
use crate::api::DiffSide;
use crate::model::diff::{
    Base, DiffModel, RevisionText, RightState, Side, compute_model, normalize, read_revision,
};
use crate::services::diff::read_working;
use crate::ui::diff::{DiffView, replace_text};

impl DiffView {
    /// Reads the revisions of a comparison in the background.
    pub(in crate::ui::diff) fn load_comparison(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(compare) = &self.compare else {
            return;
        };
        let repo = compare.repo;
        let left = self.read_side(repo, &compare.left.clone(), cx);
        cx.spawn_in(window, async move |this, cx| {
            let text = left.await;
            this.update_in(cx, |this, window, cx| this.set_left(text, window, cx))
                .ok();
        })
        .detach();
        if let Some(compare) = &self.compare
            && compare.right != DiffSide::WorkingCopy
        {
            let right = self.read_side(repo, &compare.right.clone(), cx);
            cx.spawn_in(window, async move |this, cx| {
                let text = right.await;
                this.update_in(cx, |this, window, cx| this.set_right(text, window, cx))
                    .ok();
            })
            .detach();
        }
    }

    /// A side's content: a revision from git, the working copy from disk (a left side only).
    fn read_side(
        &self,
        repo: usize,
        side: &DiffSide,
        cx: &mut Context<Self>,
    ) -> Task<RevisionText> {
        match side {
            DiffSide::Revision { rev, path, .. } => self
                .git
                .update(cx, |git, cx| read_revision(git, repo, rev, path, cx)),
            DiffSide::WorkingCopy => {
                let path = self.path.clone();
                cx.background_spawn(async move { read_working(&path) })
            }
            DiffSide::Text { text, .. } => Task::ready(match text {
                Some(text) => RevisionText::Text(text.clone()),
                None => RevisionText::Missing,
            }),
        }
    }

    /// The left side of a comparison arrived.
    fn set_left(&mut self, text: RevisionText, window: &mut Window, cx: &mut Context<Self>) {
        let (base, new_file) = match text {
            RevisionText::Text(text) if text.contains('\r') => {
                (Base::Text(normalize(&text).into()), false)
            }
            RevisionText::Text(text) => (Base::Text(text), false),
            // The file isn't there: everything on the right is new.
            RevisionText::Missing => (Base::Text("".into()), true),
            RevisionText::Unreadable => (Base::Unreadable, false),
        };
        self.apply_base(base, new_file, window, cx);
    }

    /// The right side of a comparison (a revision) arrived: a read-only editor with its text.
    fn set_right(&mut self, text: RevisionText, window: &mut Window, cx: &mut Context<Self>) {
        let Some(compare) = &mut self.compare else {
            return;
        };
        compare.right_state = match &text {
            RevisionText::Text(_) => RightState::Ready,
            RevisionText::Missing => RightState::Missing,
            RevisionText::Unreadable => RightState::Unreadable,
        };
        if let RevisionText::Text(text) = text {
            let path = self.path.clone();
            self.working = Some(cx.new(|cx| {
                let mut editor = Editor::new(Document::from_text(&text), window, cx);
                editor.set_highlight_path(&path, cx);
                editor.read_only = true;
                editor
            }));
            self.synced = None;
        }
        self.recompute(window, cx);
        cx.notify();
    }

    /// The right side of a comparison is still being read.
    pub(in crate::ui::diff) fn right_loading(&self) -> bool {
        self.compare
            .as_ref()
            .is_some_and(|compare| compare.right_state == RightState::Loading)
    }

    /// Asks the hub for the HEAD version (it keeps it per HEAD: a repeated ask is free).
    pub(in crate::ui::diff) fn reload_base(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let key = self.key.clone();
        let read = self.git.update(cx, |git, cx| git.base_text(&key, cx));
        cx.spawn_in(window, async move |this, cx| {
            let base = read.await;
            this.update_in(cx, |this, window, cx| this.set_base(base, window, cx))
                .ok();
        })
        .detach();
    }

    fn set_base(&mut self, text: Option<Arc<str>>, window: &mut Window, cx: &mut Context<Self>) {
        let git = self.git.read(cx);
        let repo = git.repo_for(&self.key);
        let head_known = repo.is_some_and(|repo| repo.status.branch.oid.is_some());
        let (base, new_file) = match text {
            Some(text) if text.contains('\r') => (Base::Text(normalize(&text).into()), false),
            Some(text) => (Base::Text(text), false),
            None if repo.is_none() && git.is_discovering() => (Base::Loading, false),
            None if repo.is_none() => (Base::NoRepository, false),
            None => match git.status_of(&self.key) {
                Some(FileStatus::Untracked | FileStatus::Added) => (Base::Text("".into()), true),
                // Before the first status, a new file looks like any other.
                _ if !head_known => (Base::Loading, false),
                Some(_) => (Base::Unreadable, false),
                None => (Base::Unreadable, false),
            },
        };
        self.apply_base(base, new_file, window, cx);
    }

    /// The left side changed: the blocks are computed again.
    pub(in crate::ui::diff) fn apply_base(
        &mut self,
        base: Base,
        new_file: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let same = match (&self.base, &base) {
            (Base::Text(old), Base::Text(new)) => Arc::ptr_eq(old, new) || old == new,
            (Base::Loading, Base::Loading)
            | (Base::Unreadable, Base::Unreadable)
            | (Base::NoRepository, Base::NoRepository) => true,
            _ => false,
        };
        if same && self.new_file == new_file {
            return;
        }
        self.base = base;
        self.new_file = new_file;
        self.recompute(window, cx);
        cx.notify();
    }

    /// Diffs the texts in the background; the latest result is drawn, with the left text it was
    /// made from.
    pub(in crate::ui::diff) fn recompute(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.right_loading() {
            return;
        }
        let Base::Text(base) = &self.base else {
            self.model = None;
            self.base_editor = None;
            return;
        };
        if self.computing.is_some() {
            self.stale = true;
            return;
        }
        let base = base.clone();
        let text = self
            .working
            .as_ref()
            .map(|editor| editor.read(cx).document.text().to_string())
            .unwrap_or_default();
        let run = cx.background_spawn(async move {
            let text: Arc<str> = match text.contains('\r') {
                true => normalize(&text).into(),
                false => text.into(),
            };
            compute_model(base, text)
        });
        self.computing = Some(cx.spawn_in(window, async move |this, cx| {
            let model = run.await;
            this.update_in(cx, |this, window, cx| this.take_model(model, window, cx))
                .ok();
        }));
    }

    fn take_model(&mut self, model: DiffModel, window: &mut Window, cx: &mut Context<Self>) {
        self.computing = None;
        self.show_base(&model.base, window, cx);
        self.model = Some(Rc::new(model));
        if self.unified {
            self.ensure_unified(window, cx);
        }
        // Its tab came forward before there was anything to show.
        if std::mem::take(&mut self.forward) {
            self.take_keyboard(window, cx);
        }
        if self.stale {
            self.stale = false;
            self.recompute(window, cx);
        }
        cx.notify();
    }

    /// The left side's read-only editor, with the text the model was made from.
    fn show_base(&mut self, text: &Arc<str>, window: &mut Window, cx: &mut Context<Self>) {
        let shown = self.model.as_ref().map(|model| model.base.clone());
        if self.new_file {
            self.base_editor = None;
        } else if let Some(editor) = &self.base_editor {
            if shown.is_none_or(|shown| !Arc::ptr_eq(&shown, text) && shown != *text) {
                replace_text(editor, text, cx);
                self.opened.clear();
            }
        } else {
            let path = self.path.clone();
            let one_side = self.working.is_none();
            self.base_editor = Some(cx.new(|cx| {
                let mut editor = Editor::new(Document::from_text(text), window, cx);
                editor.set_highlight_path(&path, cx);
                editor.read_only = true;
                // The right side has one for both.
                editor.no_scrollbar = !one_side;
                editor
            }));
            self.opened.clear();
            self.synced = None;
            self.driver = Side::Right;
        }
    }

    /// The model, if it is of the current texts (nothing changed since it was computed).
    pub(in crate::ui::diff) fn fresh_model(&self) -> Option<Rc<DiffModel>> {
        self.model
            .clone()
            .filter(|_| self.computing.is_none() && !self.stale)
    }

    /// Whether the files can be shown side by side or unified at all.
    pub(in crate::ui::diff) fn comparable(&self) -> bool {
        matches!(self.base, Base::Text(_)) && !self.binary
    }
}
