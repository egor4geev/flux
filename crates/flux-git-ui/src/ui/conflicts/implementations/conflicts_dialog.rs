use std::path::{Path, PathBuf};

use flux_git::{ConflictSide, RepoState};
use gpui::prelude::*;
use gpui::{
    App, Context, DismissEvent, Entity, EventEmitter, FocusHandle, Focusable, SharedString, Window,
};

use crate::model::conflicts::{FromDialog, Row, build_rows, mergeable, resolved_note};
use crate::ui::conflicts::{
    ConflictsDialog, OnCommit, OnMerge, abort_operation, continue_operation,
};
use crate::{Change, GitStore};
use flux_base::i18n::tr;

impl EventEmitter<DismissEvent> for ConflictsDialog {}

impl ConflictsDialog {
    /// `resolved` — a file the merge tool has just resolved, and the line about it: the dialog is back for the rest.
    pub fn new(
        git: Entity<GitStore>,
        on_merge: OnMerge,
        on_commit: OnCommit,
        resolved: Option<(usize, SharedString)>,
        cx: &mut Context<Self>,
    ) -> Self {
        let subscription = cx.observe(&git, |this, _, cx| this.rebuild(cx));
        let operation = resolved.as_ref().map(|(repo, _)| {
            let state = git.read(cx).operation(*repo).state;
            (*repo, state)
        });
        let mut dialog = Self {
            git,
            on_merge,
            on_commit,
            focus_handle: cx.focus_handle(),
            rows: Vec::new(),
            selected: Vec::new(),
            cursor: None,
            anchor: None,
            binary: Default::default(),
            resolved: resolved.map(|(_, note)| note),
            operation,
            busy: false,
            _subscription: subscription,
        };
        dialog.rebuild(cx);
        dialog
    }

    fn rebuild(&mut self, cx: &mut Context<Self>) {
        let git = self.git.read(cx);
        let several = git.repos().len() > 1;
        self.rows = build_rows(git.conflicts(), several);
        let repo = self
            .files()
            .next()
            .map(|change| change.repo)
            .or_else(|| git.repos_in_progress().first().copied());
        if let Some(repo) = repo {
            self.operation = Some((repo, git.operation(repo).state));
        }
        self.keep_selection();
        self.look_for_binary(cx);
        cx.notify();
    }

    /// Reads the start of the files not seen yet: a binary one goes whole, there is nothing to merge in it.
    fn look_for_binary(&mut self, cx: &mut Context<Self>) {
        let new: Vec<PathBuf> = self
            .files()
            .filter(|change| mergeable(change.conflict, false))
            .map(|change| change.path.clone())
            .filter(|path| !self.binary.contains_key(path))
            .collect();
        if new.is_empty() {
            return;
        }
        self.binary
            .extend(new.iter().map(|path| (path.clone(), false)));
        let read = cx.background_spawn(async move {
            let binary = |path: &PathBuf| crate::services::conflicts::is_binary_file(path);
            new.into_iter().filter(binary).collect::<Vec<_>>()
        });
        cx.spawn(async move |this, cx| {
            let binary = read.await;
            this.update(cx, |this, cx| {
                this.binary
                    .extend(binary.into_iter().map(|path| (path, true)));
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    pub(in crate::ui::conflicts) fn is_binary(&self, path: &Path) -> bool {
        self.binary.get(path).copied().unwrap_or_default()
    }

    pub(in crate::ui::conflicts) fn files(&self) -> impl Iterator<Item = &Change> {
        self.rows.iter().filter_map(|row| match row {
            Row::File(change) => Some(change),
            Row::Repo(_) => None,
        })
    }

    pub(in crate::ui::conflicts) fn at_cursor(&self) -> Option<&Change> {
        let cursor = self.cursor.as_ref()?;
        self.files().find(|change| change.path == *cursor)
    }

    /// The repository whose operation names the sides, and its state: the file at the cursor's.
    pub(in crate::ui::conflicts) fn at_work(&self, cx: &App) -> (usize, RepoState) {
        let git = self.git.read(cx);
        match self.at_cursor() {
            Some(change) => (change.repo, git.operation(change.repo).state),
            None => self.operation.unwrap_or_default(),
        }
    }

    /// Accept Yours / Theirs for the selected files, repository by repository.
    pub(in crate::ui::conflicts) fn accept(&mut self, side: ConflictSide, cx: &mut Context<Self>) {
        let changes: Vec<Change> = self
            .files()
            .filter(|change| self.selected.contains(&change.path))
            .cloned()
            .collect();
        if changes.is_empty() || self.busy {
            return;
        }
        let paths: Vec<PathBuf> = changes.iter().map(|change| change.path.clone()).collect();
        let mut by_repo: Vec<(usize, Vec<String>)> = Vec::new();
        for change in changes {
            match by_repo.iter_mut().find(|(repo, _)| *repo == change.repo) {
                Some((_, paths)) => paths.push(change.relative),
                None => by_repo.push((change.repo, vec![change.relative])),
            }
        }
        self.busy = true;
        self.resolved = None;
        cx.notify();
        let tasks: Vec<_> = by_repo
            .into_iter()
            .map(|(repo, paths)| {
                self.git
                    .update(cx, |git, cx| git.accept_side(repo, paths, side, cx))
            })
            .collect();
        // The dialog itself says when nothing is left, and offers the next step.
        let git = self.git.clone();
        cx.spawn(async move |this, cx| {
            let mut failed = false;
            for task in tasks {
                if let Err(err) = task.await {
                    failed = true;
                    git.update(cx, |git, cx| {
                        git.notify_error(tr("Couldn't resolve the conflict"), &err, cx)
                    })
                    .ok();
                }
            }
            this.update(cx, |this, cx| {
                this.busy = false;
                this.resolved = (!failed).then(|| resolved_note(&paths).into());
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// Whether the merge tool takes the file at the cursor.
    pub(in crate::ui::conflicts) fn can_merge(&self) -> bool {
        let takes = |change: &Change| mergeable(change.conflict, self.is_binary(&change.path));
        !self.busy && self.at_cursor().is_some_and(takes)
    }

    /// Merge…: the merge tool for the file at the cursor.
    pub(in crate::ui::conflicts) fn merge(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(change) = self.at_cursor().filter(|_| self.can_merge()).cloned() else {
            return;
        };
        // After the merge tool the dialog comes back with what is left.
        cx.default_global::<FromDialog>()
            .0
            .insert(change.path.clone());
        cx.emit(DismissEvent);
        (self.on_merge)(change.repo, change.path, window, cx);
    }

    /// ↵: the merge tool; with nothing left to resolve — what the operation needs next.
    pub(in crate::ui::conflicts) fn confirm(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match self.rows.is_empty() {
            true => self.go_on(window, cx),
            false => self.merge(window, cx),
        }
    }

    /// With nothing left to resolve: a merge is concluded by a commit, a rebase and the like continue, and the stash
    /// that came back is still there to look at.
    pub(in crate::ui::conflicts) fn go_on(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (repo, state) = self.at_work(cx);
        cx.emit(DismissEvent);
        match state {
            RepoState::Merging => (self.on_commit)(window, cx),
            RepoState::Rebasing | RepoState::CherryPicking | RepoState::Reverting => {
                let git = self.git.clone();
                let on_commit = |window: &mut Window, cx: &mut App| (self.on_commit)(window, cx);
                continue_operation(git, repo, on_commit, window, cx);
            }
            RepoState::Normal | RepoState::Bisecting => {
                window.dispatch_action(Box::new(crate::UnstashChanges), cx)
            }
        }
    }

    pub(in crate::ui::conflicts) fn abort(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (repo, _) = self.at_work(cx);
        cx.emit(DismissEvent);
        abort_operation(self.git.clone(), repo, window, cx);
    }
}

impl Focusable for ConflictsDialog {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}
