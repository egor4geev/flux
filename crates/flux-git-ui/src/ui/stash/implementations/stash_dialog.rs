use flux_git::{FileStatus, StashRequest};
use gpui::prelude::*;
use gpui::{
    App, ClickEvent, Context, DismissEvent, Entity, EventEmitter, FocusHandle, Focusable,
    FontWeight, Render, Window, div, px,
};

use crate::GitStore;
use crate::model::stash::DialogRepo;
use crate::ui::stash::{Confirm, Dismiss, NextRepo, PreviousRepo, StashDialog};
use flux_base::components as ui;
use flux_base::i18n::{tr, trf, trn};
use flux_base::icons::{IconName, file_icon};
use flux_base::input::{InputEvent, TextInput};
use flux_base::notifications::Notification;
use flux_base::sheet::{self, Sheet, SheetButton};
use flux_base::theme::{Theme, UiColors};

/// How many files the dialog of the selected files names before "and N more"; past a few they scroll.
const LISTED_FILES: usize = 20;

// --- The Stash Changes dialog ---

impl EventEmitter<DismissEvent> for StashDialog {}

impl StashDialog {
    pub fn new(
        git: Entity<GitStore>,
        repo: usize,
        paths: Vec<String>,
        include_untracked: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let (repos, chosen) = {
            let store = git.read(cx);
            let changes = store.changes();
            let repos: Vec<DialogRepo> = (0..store.repos().len())
                .map(|index| {
                    let count = |untracked: bool| {
                        changes
                            .iter()
                            .filter(|change| {
                                change.repo == index
                                    && (change.status == FileStatus::Untracked) == untracked
                            })
                            .count()
                    };
                    DialogRepo {
                        index,
                        name: store.repo_name(index),
                        branch: store.repos()[index].status.branch.label(),
                        tracked: count(false),
                        untracked: count(true),
                    }
                })
                .collect();
            // The asked repository; if it has nothing to stash, the first one that has.
            let has_changes = |entry: &DialogRepo| entry.tracked + entry.untracked > 0;
            let chosen = repos
                .iter()
                .position(|entry| entry.index == repo && has_changes(entry))
                .or_else(|| repos.iter().position(has_changes))
                .or_else(|| repos.iter().position(|entry| entry.index == repo))
                .unwrap_or(0);
            (repos, chosen)
        };
        let message = cx.new(|cx| TextInput::new(tr("Optional"), cx).in_dialog());
        let subscription = cx.subscribe_in(&message, window, |_, _, event, _, cx| match event {
            InputEvent::Changed => cx.notify(),
        });
        Self {
            git,
            repos,
            chosen,
            paths,
            message,
            include_untracked,
            keep_index: false,
            _subscription: subscription,
        }
    }

    /// Stashes and closes; the result is a notification.
    fn confirm(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        let Some(entry) = self.repos.get(self.chosen) else {
            return;
        };
        let repo = entry.index;
        let count = if self.paths.is_empty() {
            entry.tracked
                + if self.include_untracked {
                    entry.untracked
                } else {
                    0
                }
        } else {
            self.paths.len()
        };
        let request = StashRequest {
            message: self.message.read(cx).text().trim().to_string(),
            include_untracked: self.include_untracked,
            keep_index: self.keep_index,
            paths: self.paths.clone(),
        };
        let git = self.git.clone();
        let task = git.update(cx, |git, cx| git.stash(repo, request, cx));
        cx.spawn(async move |_, cx| {
            let result = task.await;
            git.update(cx, |git, cx| match result {
                Ok(true) => git.notify(
                    Notification::success(trn(
                        count.max(1),
                        "Stashed {n} file",
                        "Stashed {n} files",
                    )),
                    cx,
                ),
                Ok(false) => git.notify(Notification::info(tr("No local changes to stash")), cx),
                Err(err) => git.notify_error(tr("Couldn't stash the changes"), &err, cx),
            })
            .ok();
        })
        .detach();
        cx.emit(DismissEvent);
    }

    /// ↑↓: the previous / next repository (when the dialog offers a choice).
    fn choose(&mut self, step: isize, cx: &mut Context<Self>) {
        if self.repos.len() < 2 || !self.paths.is_empty() {
            return;
        }
        let last = self.repos.len() as isize - 1;
        self.chosen = (self.chosen as isize + step).clamp(0, last) as usize;
        cx.notify();
    }

    /// The repositories, when there is a choice: ↑↓ go along them.
    fn render_repos(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let ui = Theme::ui(cx);
        let rows = self.repos.iter().enumerate().map(|(slot, entry)| {
            let changes = entry.tracked + entry.untracked;
            let quiet = |text: String| {
                div()
                    .min_w_0()
                    .truncate()
                    .text_color(ui.text_muted)
                    .child(text)
            };
            sheet::list_row()
                .id(("stash-dialog-repo", slot))
                .cursor_pointer()
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.chosen = slot;
                    cx.notify();
                }))
                .child(ui::radio(
                    ("stash-dialog-radio", slot),
                    slot == self.chosen,
                    ui,
                ))
                .child(
                    div()
                        .flex_none()
                        .font_weight(FontWeight::MEDIUM)
                        .child(entry.name.clone()),
                )
                .children(entry.branch.clone().map(quiet))
                .child(div().flex_1())
                .child(quiet(trn(changes, "{n} change", "{n} changes")).flex_none())
                .into_any_element()
        });
        sheet::list("stash-dialog-repos", rows.collect::<Vec<_>>(), ui)
    }

    /// The project's changes, or those of the files chosen in the commit window, with their names.
    fn render_files(&self, ui: UiColors) -> Option<impl IntoElement + use<>> {
        if self.paths.is_empty() {
            return None;
        }
        let shown = self.paths.len().min(LISTED_FILES);
        let rows = self.paths[..shown].iter().map(|path| {
            let (dir, name) = path.rsplit_once('/').unwrap_or(("", path));
            sheet::list_row()
                .child(file_icon(name, &ui).render().size(px(14.)).flex_none())
                .child(name.to_string())
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .text_color(ui.text_muted)
                        .child(dir.to_string()),
                )
                .into_any_element()
        });
        let more = (self.paths.len() > shown).then(|| {
            sheet::list_row()
                .text_color(ui.text_muted)
                .child(trf("and {0} more", &[&(self.paths.len() - shown)]))
                .into_any_element()
        });
        let rows: Vec<_> = rows.chain(more).collect();
        Some(sheet::list("stash-dialog-files", rows, ui))
    }
}

// Focus is the message field's: nothing else in the dialog takes it, so clicks on the repositories
// and checkboxes keep typing in the field (and don't count as leaving the dialog).
impl Focusable for StashDialog {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.message.focus_handle(cx)
    }
}

impl Render for StashDialog {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ui = Theme::ui(cx);
        let only = self.paths.len();
        let (title, text) = match only {
            0 => (
                tr("Stash Changes"),
                tr("The project’s changes are put aside, and the working copy becomes clean.")
                    .to_string(),
            ),
            _ => (
                tr("Stash Selected Files"),
                trn(
                    only,
                    "The changes in {n} file are put aside.",
                    "The changes in {n} files are put aside.",
                ),
            ),
        };
        let choice = self.repos.len() > 1 && only == 0;
        let untracked = (only == 0).then(|| {
            let label = tr("Include untracked files");
            sheet::check("stash-untracked", label, None, self.include_untracked, ui).on_click(
                cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.include_untracked = !this.include_untracked;
                    cx.notify();
                }),
            )
        });
        let hint = tr("Staged changes stay in the working tree too");
        let keep_index = sheet::check(
            "stash-keep-index",
            tr("Keep index"),
            Some(hint.into()),
            self.keep_index,
            ui,
        )
        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
            this.keep_index = !this.keep_index;
            cx.notify();
        }));
        Sheet::new(IconName::Stash, title)
            .keys("StashDialog", &self.message.focus_handle(cx))
            .child(sheet::text(text, ui))
            .children(self.render_files(ui))
            .children(choice.then(|| self.render_repos(cx)))
            .child(sheet::field(tr("Message"), self.message.clone(), None, ui))
            .children(untracked)
            .child(keep_index)
            .cancel(
                tr("Cancel"),
                cx.listener(|_, _, _, cx| cx.emit(DismissEvent)),
            )
            .button(SheetButton::main(
                tr("Create Stash"),
                cx.listener(|this, _: &ClickEvent, window, cx| this.confirm(window, cx)),
            ))
            .draw(window, cx)
            .on_action(cx.listener(|this, _: &Confirm, window, cx| this.confirm(window, cx)))
            .on_action(cx.listener(|_, _: &Dismiss, _, cx| cx.emit(DismissEvent)))
            .on_action(cx.listener(|this, _: &NextRepo, _, cx| this.choose(1, cx)))
            .on_action(cx.listener(|this, _: &PreviousRepo, _, cx| this.choose(-1, cx)))
    }
}
