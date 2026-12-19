use std::path::PathBuf;

use flux_git::{ConflictSide, RepoState};
use gpui::prelude::*;
use gpui::{
    App, ClickEvent, Context, DismissEvent, Entity, EventEmitter, FocusHandle, Focusable,
    FontWeight, InteractiveElement, Render, SharedString, WeakEntity, Window, div, px,
};

use crate::base::components::{self as ui, RADIUS_SM};
use crate::base::icons::{IconName, file_icon, icon};
use crate::base::theme::{self, Theme};
use crate::git::model::conflicts::{
    FromDialog, Row, build_rows, describe, mergeable, side_changes, side_names,
};
use crate::git::ui::conflicts::{
    AcceptLeftColumn, AcceptRightColumn, ConflictsDialog, Dismiss, ExtendNext, ExtendPrevious,
    MergeSelected, SelectNext, SelectPrevious, abort_operation, continue_operation,
};
use crate::git::{Change, GitStore};
use crate::i18n::tr;
use crate::workspace::Workspace;

const WIDTH: f32 = 760.;

const HEIGHT: f32 = 420.;

const ROW_HEIGHT: f32 = 28.;

/// The column of the sides' changes, and the column of the buttons on the right.
const SIDE_COLUMN: f32 = 104.;

const BUTTONS_WIDTH: f32 = 168.;

impl EventEmitter<DismissEvent> for ConflictsDialog {}

impl ConflictsDialog {
    pub(in crate::git::ui::conflicts) fn new(
        git: Entity<GitStore>,
        workspace: WeakEntity<Workspace>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let _ = window;
        let subscription = cx.observe(&git, |this, _, cx| this.rebuild(cx));
        let mut dialog = Self {
            git,
            workspace,
            focus_handle: cx.focus_handle(),
            rows: Vec::new(),
            selected: Vec::new(),
            cursor: None,
            anchor: None,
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
        let files: Vec<PathBuf> = self.files().map(|change| change.path.clone()).collect();
        self.selected.retain(|path| files.contains(path));
        if self
            .cursor
            .as_ref()
            .is_none_or(|cursor| !files.contains(cursor))
        {
            // The selection moves on to the next file, as in JetBrains IDEs.
            self.cursor = self
                .selected
                .first()
                .cloned()
                .or_else(|| files.first().cloned());
        }
        if self.selected.is_empty()
            && let Some(cursor) = &self.cursor
        {
            self.selected.push(cursor.clone());
            self.anchor = Some(cursor.clone());
        }
        cx.notify();
    }

    fn files(&self) -> impl Iterator<Item = &Change> {
        self.rows.iter().filter_map(|row| match row {
            Row::File(change) => Some(change),
            Row::Repo(_) => None,
        })
    }

    fn selected_changes(&self) -> Vec<Change> {
        self.files()
            .filter(|change| self.selected.contains(&change.path))
            .cloned()
            .collect()
    }

    /// The repository whose state names the sides: the selected file's, otherwise the first in
    /// progress.
    fn state(&self, cx: &App) -> RepoState {
        let git = self.git.read(cx);
        let repo = self
            .selected_changes()
            .first()
            .map(|change| change.repo)
            .or_else(|| git.repos_in_progress().first().copied());
        repo.map_or(RepoState::Merging, |repo| git.operation(repo).state)
    }

    fn move_cursor(&mut self, step: isize, extend: bool, cx: &mut Context<Self>) {
        let files: Vec<PathBuf> = self.files().map(|change| change.path.clone()).collect();
        if files.is_empty() {
            return;
        }
        let current = self
            .cursor
            .as_ref()
            .and_then(|cursor| files.iter().position(|path| path == cursor));
        let next = match current {
            Some(at) => (at as isize + step).clamp(0, files.len() as isize - 1) as usize,
            None => 0,
        };
        let path = files[next].clone();
        if extend {
            let anchor = self
                .anchor
                .as_ref()
                .and_then(|anchor| files.iter().position(|path| path == anchor))
                .unwrap_or(next);
            let (from, to) = (anchor.min(next), anchor.max(next));
            self.selected = files[from..=to].to_vec();
        } else {
            self.selected = vec![path.clone()];
            self.anchor = Some(path.clone());
        }
        self.cursor = Some(path);
        cx.notify();
    }

    /// A click on a file: alone; ⌘ — added or taken away; ⇧ — the range from the last click.
    fn click(
        &mut self,
        path: PathBuf,
        event: &ClickEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let modifiers = event.modifiers();
        if event.click_count() == 2 {
            self.selected = vec![path.clone()];
            self.cursor = Some(path);
            return self.merge(window, cx);
        }
        if modifiers.secondary() {
            if let Some(at) = self.selected.iter().position(|selected| *selected == path) {
                self.selected.remove(at);
            } else {
                self.selected.push(path.clone());
            }
            self.anchor = Some(path.clone());
        } else if modifiers.shift {
            let files: Vec<PathBuf> = self.files().map(|change| change.path.clone()).collect();
            let at = files.iter().position(|file| *file == path).unwrap_or(0);
            let anchor = self
                .anchor
                .as_ref()
                .and_then(|anchor| files.iter().position(|file| file == anchor))
                .unwrap_or(at);
            let (from, to) = (anchor.min(at), anchor.max(at));
            self.selected = files[from..=to].to_vec();
        } else {
            self.selected = vec![path.clone()];
            self.anchor = Some(path.clone());
        }
        self.cursor = Some(path);
        cx.notify();
    }

    /// Accept Yours / Theirs for the selected files, repository by repository.
    fn accept(&mut self, side: ConflictSide, cx: &mut Context<Self>) {
        let changes = self.selected_changes();
        if changes.is_empty() || self.busy {
            return;
        }
        let mut by_repo: Vec<(usize, Vec<String>)> = Vec::new();
        for change in changes {
            match by_repo.iter_mut().find(|(repo, _)| *repo == change.repo) {
                Some((_, paths)) => paths.push(change.relative),
                None => by_repo.push((change.repo, vec![change.relative])),
            }
        }
        self.busy = true;
        let mut tasks = Vec::new();
        for (repo, paths) in by_repo {
            let task = self
                .git
                .update(cx, |git, cx| git.accept_side(repo, paths, side, cx));
            tasks.push(task);
        }
        // The dialog itself says when nothing is left, and offers the next step.
        let git = self.git.clone();
        cx.spawn(async move |this, cx| {
            for task in tasks {
                if let Err(err) = task.await {
                    git.update(cx, |git, cx| {
                        git.notify_error(tr("Couldn't resolve the conflict"), &err, cx)
                    })
                    .ok();
                }
            }
            this.update(cx, |this, cx| {
                this.busy = false;
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// Merge…: the merge tool for the file at the cursor (one that both sides have).
    fn merge(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let change = self
            .files()
            .find(|change| Some(&change.path) == self.cursor.as_ref())
            .cloned();
        let Some(change) = change.filter(|change| mergeable(change.conflict)) else {
            return;
        };
        // When the file is resolved, the dialog comes back with what is left (JetBrains returns to it).
        cx.default_global::<FromDialog>()
            .0
            .insert(change.path.clone());
        cx.emit(DismissEvent);
        self.workspace
            .update(cx, |workspace, cx| {
                workspace.open_merge(change.repo, change.path, window, cx)
            })
            .ok();
    }

    /// Commit… (a merge with nothing left to resolve): the commit window with the prepared message.
    fn commit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        cx.emit(DismissEvent);
        self.workspace
            .update(cx, |workspace, cx| {
                workspace.show_commit_window(true, window, cx)
            })
            .ok();
    }

    fn continue_operation(&mut self, repo: usize, window: &mut Window, cx: &mut Context<Self>) {
        cx.emit(DismissEvent);
        self.workspace
            .update(cx, |workspace, cx| {
                continue_operation(workspace, repo, window, cx)
            })
            .ok();
    }

    fn abort(&mut self, repo: usize, window: &mut Window, cx: &mut Context<Self>) {
        cx.emit(DismissEvent);
        self.workspace
            .update(cx, |workspace, cx| {
                abort_operation(workspace, repo, window, cx)
            })
            .ok();
    }

    // --- Rendering ---

    fn render_row(&self, row: &Row, cx: &mut Context<Self>) -> gpui::AnyElement {
        let ui = Theme::ui(cx);
        match row {
            Row::Repo(repo) => {
                let git = self.git.read(cx);
                let branch = git
                    .repos()
                    .get(*repo)
                    .and_then(|entry| entry.status.branch.label())
                    .unwrap_or_default();
                div()
                    .h(px(ROW_HEIGHT))
                    .px_3()
                    .flex()
                    .items_center()
                    .gap_1p5()
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(git.repo_name(*repo)),
                    )
                    .child(icon(IconName::Branch, ui.violet).size(px(12.)))
                    .child(
                        div()
                            .text_size(px(theme::TEXT_SM))
                            .text_color(ui.violet)
                            .child(branch),
                    )
                    .into_any_element()
            }
            Row::File(change) => {
                let selected = self.selected.contains(&change.path);
                let (dir, name) = match change.relative.rsplit_once('/') {
                    Some((dir, name)) => (
                        Some(flux_platform::PathStyle::NATIVE.native(dir).into_owned()),
                        name.to_string(),
                    ),
                    None => (None, change.relative.clone()),
                };
                let (ours, theirs) = side_changes(change.conflict);
                let path = change.path.clone();
                let side = |text: &'static str| {
                    let color = if text == tr("Deleted") {
                        ui.vcs_deleted
                    } else if text == tr("Added") {
                        ui.vcs_added
                    } else {
                        ui.vcs_modified
                    };
                    div()
                        .flex_none()
                        .w(px(SIDE_COLUMN))
                        .text_size(px(theme::TEXT_SM))
                        .text_color(color)
                        .child(text)
                };
                div()
                    .id(SharedString::from(
                        change.path.to_string_lossy().into_owned(),
                    ))
                    .h(px(ROW_HEIGHT))
                    .mx_1p5()
                    .px_2()
                    .flex()
                    .items_center()
                    .gap_1p5()
                    .rounded(px(RADIUS_SM))
                    .cursor_pointer()
                    .when(selected, |row| row.bg(ui.list_selected))
                    .when(!selected, |row| row.hover(move |style| style.bg(ui.hover)))
                    .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                        this.click(path.clone(), event, window, cx)
                    }))
                    .child(file_icon(&name, &ui).render().size(px(14.)))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .items_center()
                            .gap_1p5()
                            .child(div().flex_none().text_color(ui.vcs_conflict).child(name))
                            .children(dir.map(|dir| {
                                div()
                                    .min_w_0()
                                    .truncate()
                                    .text_size(px(theme::TEXT_SM))
                                    .text_color(ui.dim)
                                    .child(dir)
                            })),
                    )
                    .child(side(ours))
                    .child(side(theirs))
                    .into_any_element()
            }
        }
    }

    /// Nothing left to resolve: what concludes the operation.
    fn render_done(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let ui = Theme::ui(cx);
        let git = self.git.read(cx);
        let repo = git.repos_in_progress().first().copied();
        let state = repo.map(|repo| git.operation(repo).state);
        let mut buttons = Vec::new();
        if let (Some(repo), Some(state)) = (repo, state) {
            match state {
                RepoState::Merging => {
                    buttons.push(
                        ui::primary_button("conflicts-commit", tr("Commit…"), true, ui)
                            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                                this.commit(window, cx)
                            }))
                            .into_any_element(),
                    );
                }
                RepoState::Rebasing | RepoState::CherryPicking | RepoState::Reverting => {
                    let label = if state == RepoState::Rebasing {
                        tr("Continue Rebase")
                    } else {
                        tr("Continue")
                    };
                    buttons.push(
                        ui::primary_button("conflicts-continue", label, true, ui)
                            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                                this.continue_operation(repo, window, cx)
                            }))
                            .into_any_element(),
                    );
                }
                RepoState::Normal | RepoState::Bisecting => {}
            }
            if !matches!(state, RepoState::Normal | RepoState::Bisecting) {
                buttons.push(
                    ui::text_button("conflicts-abort", tr("Abort…"), true, ui)
                        .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                            this.abort(repo, window, cx)
                        }))
                        .into_any_element(),
                );
            }
        }
        let hint = match state {
            Some(RepoState::Merging) => Some(tr("Commit to finish the merge")),
            Some(RepoState::Rebasing) => Some(tr("Continue the rebase with the next commit")),
            Some(RepoState::CherryPicking | RepoState::Reverting) => {
                Some(tr("Continue to finish the operation"))
            }
            _ => None,
        };
        div()
            .flex_1()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap_3()
            .child(icon(IconName::CheckCircle, ui.success).size(px(22.)))
            .child(div().child(tr("All conflicts are resolved")))
            .children(hint.map(|hint| {
                div()
                    .text_size(px(theme::TEXT_SM))
                    .text_color(ui.dim)
                    .child(hint)
            }))
            .when(!buttons.is_empty(), |done| {
                done.child(div().pt_1().flex().gap_2().children(buttons))
            })
            .into_any_element()
    }

    fn render_buttons(&self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let ui = Theme::ui(cx);
        let state = self.state(cx);
        let [_, _, accept_ours, accept_theirs] = side_names(state);
        let any = !self.selected.is_empty() && !self.busy;
        let cursor = self
            .files()
            .find(|change| Some(&change.path) == self.cursor.as_ref());
        let can_merge = !self.busy && cursor.is_some_and(|change| mergeable(change.conflict));
        let keys =
            |action: &dyn gpui::Action| ui::shortcut_in(action, &self.focus_handle, window, cx);
        let (left_keys, right_keys) = (keys(&AcceptLeftColumn), keys(&AcceptRightColumn));
        let merge_keys = keys(&MergeSelected);
        let button = |id: &'static str, label: &'static str, enabled: bool, keys| {
            ui::text_button(id, label, false, ui)
                .w_full()
                .justify_center()
                .tooltip(ui::tooltip(label, keys))
                .when(!enabled, |button| button.opacity(0.5))
        };
        div()
            .flex_none()
            .w(px(BUTTONS_WIDTH))
            .h_full()
            .border_l_1()
            .border_color(ui.divider)
            .p_3()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                button("conflicts-accept-ours", accept_ours, any, left_keys).when(any, |button| {
                    button.on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                        this.accept(ConflictSide::Ours, cx)
                    }))
                }),
            )
            .child(
                button("conflicts-accept-theirs", accept_theirs, any, right_keys).when(
                    any,
                    |button| {
                        button.on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                            this.accept(ConflictSide::Theirs, cx)
                        }))
                    },
                ),
            )
            .child(
                ui::primary_button("conflicts-merge", tr("Merge…"), can_merge, ui)
                    .w_full()
                    .justify_center()
                    .tooltip(ui::tooltip(tr("Merge…"), merge_keys))
                    .when(can_merge, |button| {
                        button.on_click(
                            cx.listener(|this, _: &ClickEvent, window, cx| this.merge(window, cx)),
                        )
                    }),
            )
    }
}

impl Focusable for ConflictsDialog {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for ConflictsDialog {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ui = Theme::ui(cx);
        let git = self.git.read(cx);
        let in_progress = git.repos_in_progress();
        let subtitle = match in_progress.as_slice() {
            [] => self
                .files()
                .next()
                .map(|change| describe(git, change.repo))
                .unwrap_or_default(),
            [repo] => describe(git, *repo),
            [repo, ..] => format!("{}: {}", git.repo_name(*repo), describe(git, *repo)),
        };
        let state = self.state(cx);
        let [ours, theirs, _, _] = side_names(state);
        let count = self.files().count();
        let body = if count == 0 {
            self.render_done(cx)
        } else {
            let rows: Vec<_> = self
                .rows
                .clone()
                .iter()
                .map(|row| self.render_row(row, cx))
                .collect();
            div()
                .flex_1()
                .min_h_0()
                .flex()
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .h_full()
                        .flex()
                        .flex_col()
                        .child(
                            // Column titles over the files.
                            div()
                                .flex_none()
                                .h(px(26.))
                                .mx_1p5()
                                .px_2()
                                .flex()
                                .items_center()
                                .gap_1p5()
                                .text_size(px(theme::TEXT_XS))
                                .text_color(ui.dim)
                                .child(div().flex_1().pl(px(20.)).child(tr("Name")))
                                .child(div().flex_none().w(px(SIDE_COLUMN)).child(ours))
                                .child(div().flex_none().w(px(SIDE_COLUMN)).child(theirs)),
                        )
                        .child(
                            div()
                                .id("conflicts-files")
                                .flex_1()
                                .min_h_0()
                                .pb_2()
                                .overflow_y_scroll()
                                .children(rows),
                        ),
                )
                .child(self.render_buttons(window, cx))
                .into_any_element()
        };
        ui::popover(ui)
            .key_context("ConflictsDialog")
            .track_focus(&self.focus_handle)
            .on_action(cx.listener(|this, _: &SelectNext, _, cx| this.move_cursor(1, false, cx)))
            .on_action(
                cx.listener(|this, _: &SelectPrevious, _, cx| this.move_cursor(-1, false, cx)),
            )
            .on_action(cx.listener(|this, _: &ExtendNext, _, cx| this.move_cursor(1, true, cx)))
            .on_action(
                cx.listener(|this, _: &ExtendPrevious, _, cx| this.move_cursor(-1, true, cx)),
            )
            .on_action(cx.listener(|this, _: &MergeSelected, window, cx| this.merge(window, cx)))
            .on_action(
                cx.listener(|this, _: &AcceptLeftColumn, _, cx| {
                    this.accept(ConflictSide::Ours, cx)
                }),
            )
            .on_action(cx.listener(|this, _: &AcceptRightColumn, _, cx| {
                this.accept(ConflictSide::Theirs, cx)
            }))
            .on_action(cx.listener(|_, _: &Dismiss, _, cx| cx.emit(DismissEvent)))
            .w(px(WIDTH))
            .h(px(ui::dialog_height(HEIGHT, window)))
            .flex()
            .flex_col()
            .child(
                div()
                    .flex_none()
                    .h(px(52.))
                    .px_4()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_3()
                    .border_b_1()
                    .border_color(ui.divider)
                    .child(
                        div()
                            .min_w_0()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(icon(IconName::Merge, ui.vcs_conflict).size(px(15.)))
                            .child(
                                div()
                                    .flex_none()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(tr("Conflicts")),
                            )
                            .when(count > 0, |title| {
                                title.child(ui::badge(count.to_string(), ui.vcs_conflict))
                            })
                            .child(
                                div()
                                    .min_w_0()
                                    .truncate()
                                    .text_size(px(theme::TEXT_SM))
                                    .text_color(ui.dim)
                                    .child(subtitle),
                            ),
                    )
                    .child(
                        ui::icon_button("conflicts-close", IconName::Close, ui)
                            .on_click(cx.listener(|_, _, _, cx| cx.emit(DismissEvent))),
                    ),
            )
            .child(body)
            .child(
                div()
                    .flex_none()
                    .h(px(44.))
                    .px_4()
                    .flex()
                    .items_center()
                    .gap_2()
                    .border_t_1()
                    .border_color(ui.divider)
                    .child(if count > 0 {
                        ui::hint_bar(
                            &[
                                ("↑↓", tr("select")),
                                ("⇧↑↓", tr("several")),
                                ("↵", tr("merge…")),
                                ("esc", tr("close")),
                            ],
                            ui,
                        )
                    } else {
                        ui::hint_bar(&[("esc", tr("close"))], ui)
                    })
                    .child(div().flex_1())
                    .child(
                        ui::text_button("conflicts-close-button", tr("Close"), false, ui)
                            .on_click(cx.listener(|_, _, _, cx| cx.emit(DismissEvent))),
                    ),
            )
    }
}
