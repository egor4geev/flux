use std::collections::HashMap;
use std::time::Duration;

use flux_git::PushRequest;
use gpui::prelude::*;
use gpui::{App, Context, DismissEvent, Entity, EventEmitter, FocusHandle, Focusable, Window};

use crate::GitStore;
use crate::model::push::Loaded;
use crate::services::push::read_repo;
use crate::ui::diff_pane::DiffPane;
use crate::ui::push::{PushDialog, PushRepo, Pushed, push_and_report};
use flux_base::dialog::Dialog;
use flux_base::i18n::{tr, trf};
use flux_base::input::{InputEvent, TextInput};
use flux_git_store::GitRepo;

/// After the target branch is edited, the outgoing commits are read again after this pause.
const TARGET_DELAY: Duration = Duration::from_millis(300);

impl EventEmitter<DismissEvent> for PushDialog {}

impl PushDialog {
    /// The dialog for every repository's current branch, or (`only`) for one chosen branch.
    pub fn new(
        git: Entity<GitStore>,
        only: Option<(usize, String)>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut repos = Vec::new();
        let mut subscriptions = Vec::new();
        for pushed in outgoing_branches(git.read(cx), only.as_ref()) {
            let target = cx.new(|cx| {
                TextInput::new(tr("branch"), cx)
                    .compact()
                    .code()
                    .in_dialog()
            });
            let slot = repos.len();
            subscriptions.push(
                cx.subscribe(&target, move |this, _, event, cx| match event {
                    InputEvent::Changed => this.target_edited(slot, cx),
                }),
            );
            repos.push(PushRepo::new(pushed, target));
        }
        let changes = cx.new(|cx| DiffPane::new(git.clone(), cx).brief());
        let mut dialog = Self {
            git,
            file: 0,
            changes,
            focus_handle: cx.focus_handle(),
            repos,
            selected: None,
            files: HashMap::new(),
            counts: HashMap::new(),
            tags: false,
            _subscriptions: subscriptions,
        };
        for slot in 0..dialog.repos.len() {
            dialog.load(slot, None, window, cx);
        }
        dialog
    }

    /// Reads a repository's remotes, the target (the upstream, or a branch of the same name) and
    /// the outgoing commits; `target` — the edited target branch.
    fn load(
        &mut self,
        slot: usize,
        target: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(item) = self.repos.get_mut(slot) else {
            return;
        };
        let Some(branch) = item.branch.clone() else {
            item.loading = false;
            return;
        };
        item.loading = true;
        let repo = item.repo.clone();
        let upstream = item.upstream.clone();
        let chosen = item.remote_name().map(str::to_string);
        let local_rev = item.local_rev.clone();
        let read = cx.background_spawn(async move {
            read_repo(
                &repo,
                &branch,
                &local_rev,
                upstream.as_deref(),
                chosen.as_deref(),
                target,
            )
        });
        let task = cx.spawn_in(window, async move |this, cx| {
            let loaded = read.await;
            this.update_in(cx, |this, window, cx| this.loaded(slot, loaded, window, cx))
                .ok();
        });
        self.repos[slot].reload = Some(task);
    }

    fn loaded(&mut self, slot: usize, loaded: Loaded, window: &mut Window, cx: &mut Context<Self>) {
        let first_load = self.repos[slot].remotes.is_empty() && self.repos[slot].loading;
        let item = &mut self.repos[slot];
        item.loading = false;
        item.remotes = loaded.remotes;
        item.remote = loaded.remote;
        item.exists = loaded.exists;
        item.commits = loaded.commits;
        item.error = loaded.error;
        let target = item.target.clone();
        if target.read(cx).text() != loaded.target {
            target.update(cx, |input, cx| input.set_text(&loaded.target, cx));
        }
        if first_load {
            let pushable = self.repos[slot].pushable(cx);
            self.repos[slot].checked = pushable;
        }
        if self.selected.is_none_or(|(at, _)| at == slot) {
            self.selected = self
                .repos
                .iter()
                .position(|item| !item.commits.is_empty())
                .map(|at| (at, 0));
            self.load_files(cx);
        }
        let _ = window;
        cx.notify();
    }

    /// The target branch was edited: the outgoing commits are read again after a pause.
    fn target_edited(&mut self, slot: usize, cx: &mut Context<Self>) {
        let Some(item) = self.repos.get(slot) else {
            return;
        };
        if item.loading {
            return;
        }
        let target = item.target.read(cx).text();
        let task = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(TARGET_DELAY).await;
            this.update(cx, |this, cx| {
                let Some(item) = this.repos.get_mut(slot) else {
                    return;
                };
                let Some(branch) = item.branch.clone() else {
                    return;
                };
                let repo = item.repo.clone();
                let remote = item.remote_name().map(str::to_string);
                let target = target.clone();
                let local_rev = item.local_rev.clone();
                let read = cx.background_spawn(async move {
                    read_repo(
                        &repo,
                        &branch,
                        &local_rev,
                        None,
                        remote.as_deref(),
                        Some(target),
                    )
                });
                let reload = cx.spawn(async move |this, cx| {
                    let loaded = read.await;
                    this.update(cx, |this, cx| {
                        if let Some(item) = this.repos.get_mut(slot) {
                            item.exists = loaded.exists;
                            item.commits = loaded.commits;
                            item.error = loaded.error;
                            item.checked = item.pushable(cx) && item.checked;
                        }
                        cx.notify();
                    })
                    .ok();
                });
                item.reload = Some(reload);
            })
            .ok();
        });
        self.repos[slot].reload = Some(task);
    }

    /// The next remote of a repository (a click on the remote's name).
    pub(in crate::ui::push) fn next_remote(
        &mut self,
        slot: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(item) = self.repos.get_mut(slot) else {
            return;
        };
        if item.remotes.len() < 2 {
            return;
        }
        item.remote = Some(item.remote.map_or(0, |at| (at + 1) % item.remotes.len()));
        let target = item.target.read(cx).text();
        self.load(slot, Some(target), window, cx);
    }

    pub(in crate::ui::push) fn load_files(&mut self, cx: &mut Context<Self>) {
        self.file = 0;
        let Some((slot, at)) = self.selected else {
            return;
        };
        let Some(commit) = self.repos.get(slot).and_then(|item| item.commits.get(at)) else {
            return;
        };
        if self.files.contains_key(&commit.oid) {
            return;
        }
        let oid = commit.oid.clone();
        let repo = self.repos[slot].repo.clone();
        let read = cx.background_spawn({
            let oid = oid.clone();
            let repo = repo.clone();
            async move { flux_git::commit_files(&repo, &oid).unwrap_or_default() }
        });
        cx.spawn(async move |this, cx| {
            let files = read.await;
            this.update(cx, |this, cx| {
                this.files.insert(oid.clone(), files);
                cx.notify();
            })
            .ok();
            // The lines come after the files are on screen.
            let counts = cx.background_spawn({
                let oid = oid.clone();
                async move { flux_git::commit_line_counts(&repo, &oid).unwrap_or_default() }
            });
            let counts = counts.await;
            this.update(cx, |this, cx| {
                this.counts.insert(oid, counts);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// The commits in order, across repositories.
    fn commit_slots(&self) -> Vec<(usize, usize)> {
        self.repos
            .iter()
            .enumerate()
            .flat_map(|(slot, item)| (0..item.commits.len()).map(move |at| (slot, at)))
            .collect()
    }

    pub(in crate::ui::push) fn move_selection(&mut self, step: isize, cx: &mut Context<Self>) {
        let slots = self.commit_slots();
        if slots.is_empty() {
            return;
        }
        let current = self
            .selected
            .and_then(|selected| slots.iter().position(|slot| *slot == selected));
        let next = match current {
            Some(at) => (at as isize + step).clamp(0, slots.len() as isize - 1) as usize,
            None => 0,
        };
        self.selected = Some(slots[next]);
        self.load_files(cx);
        cx.notify();
    }

    /// Pushes the checked repositories; `force` — with lease, after a question.
    pub(in crate::ui::push) fn push(
        &mut self,
        force: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let requests: Vec<(usize, PushRequest)> = self
            .repos
            .iter()
            .filter(|item| item.goes(self.tags && !force, cx))
            .filter_map(|item| {
                let branch = item.branch.clone()?;
                let remote = item.remote_name()?.to_string();
                let target = item.target.read(cx).text().trim().to_string();
                let upstream = format!("{remote}/{target}");
                Some((
                    item.index,
                    PushRequest {
                        remote,
                        local_branch: branch,
                        remote_branch: target,
                        // A branch without an upstream (or pushed elsewhere) tracks its target.
                        set_upstream: item.upstream.as_deref() != Some(upstream.as_str()),
                        force_with_lease: force,
                        tags: self.tags,
                    },
                ))
            })
            .collect();
        if requests.is_empty() {
            return;
        }
        if force {
            let names: Vec<String> = requests
                .iter()
                .map(|(_, request)| {
                    format!(
                        "{} → {}/{}",
                        request.local_branch, request.remote, request.remote_branch
                    )
                })
                .collect();
            let title = match requests.as_slice() {
                [(_, request)] => {
                    let target = format!("{}/{}", request.remote, request.remote_branch);
                    trf("Overwrite “{0}”?", &[&target])
                }
                _ => tr("Overwrite the branches on the server?").to_string(),
            };
            let mut question = Dialog::warning(title).message(tr(
                "The branch on the server becomes the same as yours, unless someone pushed to it since your last fetch.",
            ));
            if names.len() > 1 {
                question = question.details(names.join("\n"));
            }
            let answer = question
                .danger(tr("Overwrite"))
                .cancel(tr("Cancel"))
                .show(window, cx);
            cx.spawn_in(window, async move |this, cx| {
                if answer.await == Some(0) {
                    this.update_in(cx, |this, window, cx| this.start(requests, window, cx))
                        .ok();
                }
            })
            .detach();
            return;
        }
        self.start(requests, window, cx);
    }

    /// Hands the pushes to the git hub and closes: progress goes to the status bar, the result to a
    /// notification.
    fn start(
        &mut self,
        requests: Vec<(usize, PushRequest)>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        for (repo, request) in requests {
            push_and_report(self.git.clone(), repo, request, window, cx);
        }
        cx.emit(DismissEvent);
    }

    /// There is something for the push; `tags` — tags alone will do.
    pub(in crate::ui::push) fn can_push(&self, tags: bool, cx: &App) -> bool {
        self.repos.iter().any(|item| item.goes(tags, cx))
    }
}

impl Focusable for PushDialog {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

/// What the dialog offers: the current branch of every repository, or the one branch asked for.
fn outgoing_branches(store: &GitStore, only: Option<&(usize, String)>) -> Vec<Pushed> {
    let pushed = |(index, entry): (usize, &GitRepo)| {
        let status = &entry.status.branch;
        let (branch, upstream, local_rev) = match only {
            None => (
                status.head.clone(),
                status.upstream.clone(),
                "HEAD".to_string(),
            ),
            Some((repo, _)) if *repo != index => return None,
            Some((_, branch)) if status.head.as_ref() == Some(branch) => (
                Some(branch.clone()),
                status.upstream.clone(),
                "HEAD".to_string(),
            ),
            Some((_, branch)) => {
                let refs = store.refs(index);
                let upstream = refs.local(branch).and_then(|local| local.upstream.clone());
                (
                    Some(branch.clone()),
                    upstream,
                    format!("refs/heads/{branch}"),
                )
            }
        };
        Some(Pushed {
            index,
            repo: entry.repo.clone(),
            branch,
            upstream,
            local_rev,
        })
    };
    store
        .repos()
        .iter()
        .enumerate()
        .filter_map(pushed)
        .collect()
}
