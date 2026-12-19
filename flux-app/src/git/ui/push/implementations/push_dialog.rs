use std::collections::HashMap;
use std::time::Duration;

use flux_git::{FileStatus, PushRequest};
use gpui::prelude::*;
use gpui::{
    App, ClickEvent, Context, DismissEvent, Entity, EventEmitter, FocusHandle, Focusable,
    FontWeight, Render, Window, div, px,
};

use crate::base::components::{self as ui, RADIUS_SM};
use crate::base::dialog::Dialog;
use crate::base::icons::{IconName, file_icon, icon};
use crate::base::input::{InputEvent, TextInput};
use crate::base::theme::{self, Theme};
use crate::git::model::push::{Loaded, age, now_seconds};
use crate::git::services::push::read_repo;
use crate::git::ui::push::{
    Confirm, ConfirmTarget, Dismiss, PushDialog, PushRepo, Pushed, SelectNext, SelectPrevious,
    note, push_and_report,
};
use crate::git::{self, CheckState, GitStore};
use crate::i18n::tr;

const WIDTH: f32 = 820.;

const HEIGHT: f32 = 500.;

const FILES_WIDTH: f32 = 300.;

const ROW_HEIGHT: f32 = 28.;

/// After the target branch is edited, the outgoing commits are read again after this pause.
const TARGET_DELAY: Duration = Duration::from_millis(300);

impl EventEmitter<DismissEvent> for PushDialog {}

impl PushDialog {
    /// The dialog for every repository's current branch, or (`only`) for one chosen branch.
    pub(in crate::git::ui::push) fn new(
        git: Entity<GitStore>,
        only: Option<(usize, String)>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut repos = Vec::new();
        let mut subscriptions = Vec::new();
        let store = git.read(cx);
        let entries: Vec<Pushed> = store
            .repos()
            .iter()
            .enumerate()
            .filter_map(|(index, entry)| {
                let status = &entry.status.branch;
                match &only {
                    None => Some(Pushed {
                        index,
                        repo: entry.repo.clone(),
                        branch: status.head.clone(),
                        upstream: status.upstream.clone(),
                        local_rev: "HEAD".to_string(),
                    }),
                    Some((repo, branch)) if *repo == index => {
                        let current = status.head.as_deref() == Some(branch.as_str());
                        let upstream = match current {
                            true => status.upstream.clone(),
                            false => store
                                .refs(index)
                                .local(branch)
                                .and_then(|local| local.upstream.clone()),
                        };
                        let local_rev = match current {
                            true => "HEAD".to_string(),
                            false => format!("refs/heads/{branch}"),
                        };
                        Some(Pushed {
                            index,
                            repo: entry.repo.clone(),
                            branch: Some(branch.clone()),
                            upstream,
                            local_rev,
                        })
                    }
                    Some(_) => None,
                }
            })
            .collect();
        for Pushed {
            index,
            repo,
            branch,
            upstream,
            local_rev,
        } in entries
        {
            let name = repo
                .work_dir
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default();
            let target = cx.new(|cx| TextInput::new(tr("branch"), cx).compact().code());
            let slot = repos.len();
            subscriptions.push(
                cx.subscribe(&target, move |this, _, event, cx| match event {
                    InputEvent::Changed => this.target_edited(slot, cx),
                }),
            );
            repos.push(PushRepo {
                index,
                repo,
                name,
                branch,
                local_rev,
                upstream,
                remotes: Vec::new(),
                remote: None,
                target,
                exists: true,
                commits: Vec::new(),
                checked: false,
                loading: true,
                error: None,
                reload: None,
            });
        }
        let mut dialog = Self {
            git,
            focus_handle: cx.focus_handle(),
            repos,
            selected: None,
            files: HashMap::new(),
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
    fn next_remote(&mut self, slot: usize, window: &mut Window, cx: &mut Context<Self>) {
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

    fn load_files(&mut self, cx: &mut Context<Self>) {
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
            async move { flux_git::commit_files(&repo, &oid).unwrap_or_default() }
        });
        cx.spawn(async move |this, cx| {
            let files = read.await;
            this.update(cx, |this, cx| {
                this.files.insert(oid, files);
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

    fn move_selection(&mut self, step: isize, cx: &mut Context<Self>) {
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
    fn push(&mut self, force: bool, window: &mut Window, cx: &mut Context<Self>) {
        let requests: Vec<(usize, PushRequest)> = self
            .repos
            .iter()
            .filter(|item| item.checked && item.pushable(cx))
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
            let answer = Dialog::warning(tr("Force push?"))
                .message(tr("The remote branch is overwritten with yours, unless someone pushed to it since your last fetch (--force-with-lease)."))
                .details(names.join("\n"))
                .danger(tr("Force Push"))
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

    fn can_push(&self, cx: &App) -> bool {
        self.repos
            .iter()
            .any(|item| item.checked && item.pushable(cx))
    }

    // --- Rendering ---

    fn render_repo(&self, slot: usize, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let ui = Theme::ui(cx);
        let item = &self.repos[slot];
        let several = self.repos.len() > 1;
        let pushable = item.pushable(cx);
        let state = if item.checked && pushable {
            CheckState::Checked
        } else {
            CheckState::Unchecked
        };
        let head = div()
            .flex_none()
            .h(px(ROW_HEIGHT + 4.))
            .px_2()
            .flex()
            .items_center()
            .gap_1p5()
            .when(several && pushable, |row| {
                row.child(
                    ui::checkbox(("push-repo", slot), state, ui).on_click(cx.listener(
                        move |this, _: &ClickEvent, _, cx| {
                            if let Some(item) = this.repos.get_mut(slot) {
                                item.checked = !item.checked;
                            }
                            cx.notify();
                        },
                    )),
                )
            })
            .when(several, |row| {
                row.child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(item.name.clone()),
                )
            })
            .child(icon(IconName::Branch, ui.violet).size(px(13.)))
            .child(
                div().text_color(ui.violet).child(
                    item.branch
                        .clone()
                        .unwrap_or_else(|| tr("detached HEAD").into()),
                ),
            );
        let head = match (&item.branch, item.remote_name()) {
            (None, _) => head,
            (Some(_), None) if !item.loading => head,
            (Some(_), _) => {
                let remote = item.remote_name().unwrap_or("…").to_string();
                let several_remotes = item.remotes.len() > 1;
                head.child(icon(IconName::ArrowRight, ui.dim).size(px(12.)))
                    .child(
                        div()
                            .id(("push-remote", slot))
                            .px_1()
                            .rounded(px(RADIUS_SM))
                            .text_color(ui.text_muted)
                            .when(several_remotes, |chip| {
                                chip.cursor_pointer()
                                    .hover(move |style| style.bg(ui.hover))
                                    .tooltip(ui::tooltip(tr("Another remote"), None))
                                    .on_click(cx.listener(
                                        move |this, _: &ClickEvent, window, cx| {
                                            this.next_remote(slot, window, cx)
                                        },
                                    ))
                            })
                            .child(remote),
                    )
                    .child(div().text_color(ui.dim).child(":"))
                    .child(
                        div()
                            .key_context("PushTarget")
                            .w(px(180.))
                            .on_action(cx.listener(|this, _: &ConfirmTarget, window, _| {
                                window.focus(&this.focus_handle)
                            }))
                            .child(item.target.clone()),
                    )
                    .when(!item.exists && !item.loading, |row| {
                        row.child(ui::badge(tr("New"), ui.green))
                    })
            }
        };
        // What the body says, to key its fade by.
        let state: usize = if item.loading {
            0
        } else if item.branch.is_none() || item.remotes.is_empty() || item.error.is_some() {
            1
        } else if item.commits.is_empty() {
            2
        } else {
            3
        };
        let body: gpui::AnyElement = if item.loading {
            note(tr("Reading…"), ui).into_any_element()
        } else if item.branch.is_none() {
            note(tr("HEAD is detached: check out a branch to push"), ui).into_any_element()
        } else if item.remotes.is_empty() {
            note(tr("No remotes: add one with git remote add"), ui).into_any_element()
        } else if let Some(error) = &item.error {
            note(error.clone(), ui)
                .text_color(ui.error)
                .into_any_element()
        } else if item.commits.is_empty() && item.exists {
            note(tr("Nothing to push"), ui).into_any_element()
        } else if item.commits.is_empty() {
            note(tr("A new branch without commits of its own"), ui).into_any_element()
        } else {
            let now = now_seconds();
            div()
                .flex()
                .flex_col()
                .children(item.commits.iter().enumerate().map(|(at, commit)| {
                    let selected = self.selected == Some((slot, at));
                    div()
                        .id(("push-commit", slot * 10_000 + at))
                        .h(px(ROW_HEIGHT))
                        .mx_1()
                        .px_2()
                        .flex()
                        .items_center()
                        .gap_2()
                        .rounded(px(RADIUS_SM))
                        .cursor_pointer()
                        .when(selected, |row| row.bg(ui.list_selected))
                        .when(!selected, |row| row.hover(move |style| style.bg(ui.hover)))
                        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                            this.selected = Some((slot, at));
                            this.load_files(cx);
                            cx.notify();
                        }))
                        .child(div().flex_none().size(px(7.)).rounded(px(4.)).bg(ui.accent))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .child(commit.summary.clone()),
                        )
                        .child(
                            div()
                                .flex_none()
                                .font_family(theme::code_font())
                                .text_size(px(theme::TEXT_SM))
                                .text_color(ui.dim)
                                .child(commit.short.clone()),
                        )
                        .child(
                            div()
                                .flex_none()
                                .text_size(px(theme::TEXT_SM))
                                .text_color(ui.dim)
                                .child(format!("{}, {}", commit.author, age(now, commit.time))),
                        )
                }))
                .into_any_element()
        };
        // Read, the commits fade in and the dialog grows to them instead of jumping.
        let body = crate::base::motion::Appear::fade().apply(
            ("push-body-state", state),
            div().flex().flex_col().child(body),
        );
        div()
            .flex()
            .flex_col()
            .pb_2()
            .child(head)
            .child(crate::base::motion::glide_height(("push-body", slot), body))
    }

    fn render_files(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let ui = Theme::ui(cx);
        let commit = self
            .selected
            .and_then(|(slot, at)| self.repos.get(slot)?.commits.get(at));
        let files = commit.and_then(|commit| self.files.get(&commit.oid));
        let content: gpui::AnyElement = match (commit, files) {
            (None, _) => note(tr("Select a commit to see its files"), ui).into_any_element(),
            (Some(_), None) => note(tr("Reading…"), ui).into_any_element(),
            (Some(_), Some(files)) => div()
                .flex()
                .flex_col()
                .children(files.iter().map(|(status, path)| {
                    let (dir, name) = match path.rsplit_once('/') {
                        Some((dir, name)) => (Some(dir.to_string()), name.to_string()),
                        None => (None, path.clone()),
                    };
                    div()
                        .h(px(ROW_HEIGHT - 2.))
                        .px_3()
                        .flex()
                        .items_center()
                        .gap_1p5()
                        .whitespace_nowrap()
                        .child(file_icon(&name, &ui).render().size(px(14.)))
                        .child(
                            div()
                                .min_w_0()
                                .truncate()
                                .text_color(git::status_color(*status, &ui))
                                .when(*status == FileStatus::Deleted, |name| name.line_through())
                                .child(name),
                        )
                        .children(dir.map(|dir| {
                            div()
                                .min_w_0()
                                .truncate()
                                .text_size(px(theme::TEXT_SM))
                                .text_color(ui.dim)
                                .child(dir)
                        }))
                }))
                .into_any_element(),
        };
        div()
            .id("push-files")
            .flex_none()
            .w(px(FILES_WIDTH))
            .h_full()
            .border_l_1()
            .border_color(ui.divider)
            .pt_2()
            .overflow_y_scroll()
            .child(content)
    }
}

impl Focusable for PushDialog {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for PushDialog {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ui = Theme::ui(cx);
        let can_push = self.can_push(cx);
        let repos: Vec<_> = (0..self.repos.len())
            .map(|slot| self.render_repo(slot, cx).into_any_element())
            .collect();
        let push_keys = ui::shortcut_for(&Confirm, cx);
        ui::popover(ui)
            .key_context("PushDialog")
            .track_focus(&self.focus_handle)
            .on_action(cx.listener(|this, _: &Confirm, window, cx| this.push(false, window, cx)))
            .on_action(cx.listener(|_, _: &Dismiss, _, cx| cx.emit(DismissEvent)))
            .on_action(cx.listener(|this, _: &SelectNext, _, cx| this.move_selection(1, cx)))
            .on_action(cx.listener(|this, _: &SelectPrevious, _, cx| this.move_selection(-1, cx)))
            .w(px(WIDTH))
            .h(px(ui::dialog_height(HEIGHT, window)))
            .flex()
            .flex_col()
            .child(
                div()
                    .flex_none()
                    .h(px(44.))
                    .px_4()
                    .flex()
                    .items_center()
                    .justify_between()
                    .border_b_1()
                    .border_color(ui.divider)
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(icon(IconName::Push, ui.text_muted).size(px(15.)))
                            .child(tr("Push Commits")),
                    )
                    .child(
                        ui::icon_button("push-close", IconName::Close, ui)
                            .on_click(cx.listener(|_, _, _, cx| cx.emit(DismissEvent))),
                    ),
            )
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .child(
                        div()
                            .id("push-commits")
                            .flex_1()
                            .min_w_0()
                            .h_full()
                            .pt_2()
                            .overflow_y_scroll()
                            .children(repos),
                    )
                    .child(self.render_files(cx)),
            )
            .child(
                div()
                    .flex_none()
                    .h(px(52.))
                    .px_4()
                    .flex()
                    .items_center()
                    .gap_2()
                    .border_t_1()
                    .border_color(ui.divider)
                    .child(
                        div()
                            .id("push-tags")
                            .flex()
                            .items_center()
                            .gap_1p5()
                            .cursor_pointer()
                            .text_size(px(theme::TEXT_SM))
                            .text_color(ui.text_muted)
                            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                                this.tags = !this.tags;
                                cx.notify();
                            }))
                            .child(ui::checkbox(
                                "push-tags-check",
                                if self.tags {
                                    CheckState::Checked
                                } else {
                                    CheckState::Unchecked
                                },
                                ui,
                            ))
                            .child(tr("Push tags")),
                    )
                    .child(div().flex_1())
                    .child(
                        ui::text_button("push-cancel", tr("Cancel"), false, ui)
                            .on_click(cx.listener(|_, _, _, cx| cx.emit(DismissEvent))),
                    )
                    .child(
                        ui::available(
                            ui::text_button("push-force", tr("Force Push…"), true, ui),
                            can_push,
                        )
                        .when(can_push, |button| {
                            button.on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                                this.push(true, window, cx)
                            }))
                        }),
                    )
                    .child(
                        ui::available(
                            ui::primary_button("push-button", tr("Push"), can_push, ui),
                            can_push,
                        )
                        .tooltip(ui::tooltip(tr("Push"), push_keys))
                        .when(can_push, |button| {
                            button.on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                                this.push(false, window, cx)
                            }))
                        }),
                    ),
            )
    }
}
