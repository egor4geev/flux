//! Opening: the versions read from the index, the panes made of them; the file's status while the window is open.

use std::path::{Path, PathBuf};

use flux_core::Document;
use flux_git::{ConflictKind, ConflictVersions};
use gpui::prelude::*;
use gpui::{App, Context, Entity, Focusable, Window};

use crate::api::MergeViewEvent;
use crate::file_mtime;
use crate::model::merge::{
    LineSpans, MergeModel, Pane, Side, Spot, WORD_DIFF_MAX_LINES, line_spans, one_sided,
    side_labels, side_names,
};
use crate::repository::GitStore;
use crate::services::merge::canonical;
use crate::ui::merge::{MergeView, Panes, State};
use crate::{Autoscroll, Editor, EditorEvent};
use flux_base::i18n::{tr, trf};
use flux_base::notifications::Notification;

impl MergeView {
    /// The merge tool for a conflicted file (`path` absolute) of repository `repo`.
    pub fn new(
        repo: usize,
        path: PathBuf,
        git: Entity<GitStore>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let key = canonical(&path);
        let relative = git
            .read(cx)
            .repos()
            .get(repo)
            .and_then(|entry| entry.repo.relative(&key));
        let subscriptions = vec![cx.observe_in(&git, window, |this, _, window, cx| {
            this.git_changed(window, cx)
        })];
        let mut view = Self {
            repo,
            written: file_mtime(&path),
            path,
            key,
            relative,
            git,
            state: State::Loading,
            was_conflicted: false,
            finishing: false,
            asking: false,
            focus_handle: cx.focus_handle(),
            _subscriptions: subscriptions,
        };
        view.load(window, cx);
        view
    }

    /// The conflict kind of the file, from the status; `None` — it isn't conflicted.
    fn conflict(&self, cx: &App) -> Option<Option<ConflictKind>> {
        self.git
            .read(cx)
            .conflicts()
            .into_iter()
            .find(|change| change.path == self.key)
            .map(|change| change.conflict)
    }

    /// Reads the three versions in the background.
    fn load(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(relative) = self.relative.clone() else {
            self.state = State::Note(tr("The file is not in a Git repository").into());
            return;
        };
        let Some(kind) = self.conflict(cx) else {
            self.state = State::Note(tr("The file has no conflicts").into());
            return;
        };
        self.was_conflicted = true;
        if let Some(reason) = kind.and_then(one_sided) {
            self.state = State::OneSided(tr(reason).into());
            return;
        }
        let read = self.git.update(cx, |git, cx| {
            git.conflict_versions(self.repo, &relative, cx)
        });
        cx.spawn_in(window, async move |this, cx| {
            let versions = read.await;
            this.update_in(cx, |this, window, cx| {
                this.loaded(versions, window, cx);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn loaded(
        &mut self,
        versions: Result<ConflictVersions, flux_git::GitError>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let versions = match versions {
            Ok(versions) => versions,
            Err(err) => {
                self.state =
                    State::Note(trf("Can't read the file's versions: {0}", &[&err]).into());
                return;
            }
        };
        let (Some(ours), Some(theirs)) = (&versions.ours, &versions.theirs) else {
            self.state = State::OneSided(tr("One side has no such file").into());
            return;
        };
        let base = versions.base.as_deref().unwrap_or_default();
        if [base, ours.as_slice(), theirs.as_slice()]
            .into_iter()
            .any(flux_git::is_binary)
        {
            self.state = State::OneSided(tr("The file is binary").into());
            return;
        }
        let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).replace("\r\n", "\n");
        let crlf = ours.windows(2).any(|pair| pair == b"\r\n");
        let (base, ours, theirs) = (text(base), text(ours), text(theirs));
        self.show(
            MergeModel::new(&base, &ours, &theirs),
            crlf,
            [&ours, &theirs],
            window,
            cx,
        );
    }

    /// Makes the panes; the caret goes to the first conflict.
    fn show(
        &mut self,
        model: MergeModel,
        crlf: bool,
        [ours, theirs]: [&str; 2],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let words = changed_words(&model);
        let left = pane(ours, &self.path, true, window, cx);
        let right = pane(theirs, &self.path, true, window, cx);
        right.update(cx, |editor, _| editor.no_scrollbar = false);
        let result = pane(&model.initial, &self.path, false, window, cx);
        self._subscriptions
            .push(cx.subscribe(&result, |this, _, event: &EditorEvent, cx| {
                if *event == EditorEvent::Edited {
                    this.result_edited(cx);
                }
            }));
        let git = self.git.read(cx);
        let state = git.operation(self.repo).state;
        let [left_name, right_name] = side_names(state, git.conflict_sides(self.repo));
        let [left_label, right_label] = side_labels(state);
        let first = model.first_stop();
        self.state = State::Ready(Box::new(Panes {
            model,
            left,
            result,
            right,
            words,
            crlf,
            driver: Pane::Result,
            synced: None,
            spot: Spot::default(),
            carets: [0; 3],
            rows: Vec::new(),
            captions: [(left_label, left_name), (right_label, right_name)],
            flashes: Vec::new(),
        }));
        if let Some(first) = first {
            self.go_to(first, cx);
            // The window opens with it in the middle, not at the edge.
            if let State::Ready(panes) = &self.state {
                let result = panes.result.clone();
                result.update(cx, |editor, _| editor.autoscroll = Some(Autoscroll::Middle));
            }
        }
        if self.focus_handle.contains_focused(window, cx) {
            window.focus(&self.focus_handle(cx));
        }
    }

    /// The git status changed: a file that stopped being conflicted closes the window; one that
    /// became conflicted (the window opened before the status knew) loads.
    fn git_changed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.finishing {
            return;
        }
        let conflicted = self.conflict(cx).is_some();
        if self.was_conflicted && !conflicted {
            self.say_resolved_elsewhere(cx);
            return cx.emit(MergeViewEvent::Close);
        }
        if !self.was_conflicted && conflicted && matches!(self.state, State::Note(_)) {
            self.load(window, cx);
        }
        cx.notify();
    }

    /// The conflict was resolved somewhere else (a terminal, an agent), and what was chosen here goes
    /// with the window: it says so.
    fn say_resolved_elsewhere(&self, cx: &mut Context<Self>) {
        if !self.is_modified(cx) {
            return;
        }
        let title = trf(
            "The conflict in {0} was resolved elsewhere",
            &[&self.title()],
        );
        let notification = Notification::info(title).body(tr(
            "The file stays as it was resolved there. What you chose in the merge window was not written.",
        ));
        self.git.update(cx, |git, cx| git.notify(notification, cx));
    }
}

/// The editor of a pane; only the right one has a scrollbar, for all three.
fn pane(
    text: &str,
    path: &Path,
    read_only: bool,
    window: &mut Window,
    cx: &mut Context<MergeView>,
) -> Entity<Editor> {
    let host = Some(cx.entity_id());
    cx.new(|cx| {
        let mut editor = Editor::new(Document::from_text(text), window, cx);
        editor.set_highlight_path(path, cx);
        editor.read_only = read_only;
        editor.no_scrollbar = true;
        editor.soft_wrap = Some(false);
        editor.recorded_changes = (!read_only).then(Vec::new);
        editor.come_forward(host, cx);
        editor
    })
}

/// The changed words of each conflict, on its left side and on its right one.
fn changed_words(model: &MergeModel) -> Vec<(LineSpans, LineSpans)> {
    let words = |block: &crate::model::merge::Block| {
        let small = block.chunk.ours.len() <= WORD_DIFF_MAX_LINES
            && block.chunk.theirs.len() <= WORD_DIFF_MAX_LINES;
        if !block.is_conflict() || !small {
            return (Vec::new(), Vec::new());
        }
        let left = model.side_text(block, Side::Left);
        let right = model.side_text(block, Side::Right);
        let (removed, added) = flux_git::diff_words(left, right);
        (line_spans(left, &removed), line_spans(right, &added))
    };
    model.blocks.iter().map(words).collect()
}
