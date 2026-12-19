use flux_git::{FileStatus, StashRequest};
use gpui::prelude::*;
use gpui::{
    App, ClickEvent, Context, DismissEvent, Entity, EventEmitter, FocusHandle, Focusable,
    FontWeight, Render, SharedString, Window, div, px,
};

use crate::base::components::{self as ui, CheckState, RADIUS_SM};
use crate::base::icons::{IconName, icon};
use crate::base::input::{InputEvent, TextInput};
use crate::base::notifications::Notification;
use crate::base::theme::{self, Theme};
use crate::git::GitStore;
use crate::git::model::stash::DialogRepo;
use crate::git::ui::stash::{Confirm, Dismiss, NextRepo, PreviousRepo, StashDialog};
use crate::i18n::{tr, trf, trn};

/// How many files a "Stash Selected Files" dialog names before "and N more".
const LISTED_FILES: usize = 3;

const DIALOG_WIDTH: f32 = 440.;

// --- The Stash Changes dialog ---

impl EventEmitter<DismissEvent> for StashDialog {}

impl StashDialog {
    pub(in crate::git::ui::stash) fn new(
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
        let message = cx.new(|cx| TextInput::new(tr("Message (optional)"), cx).code());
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

    fn render_repos(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let ui = Theme::ui(cx);
        div()
            .flex()
            .flex_col()
            .gap_0p5()
            .children(self.repos.iter().enumerate().map(|(slot, entry)| {
                let selected = slot == self.chosen;
                let changes = entry.tracked + entry.untracked;
                div()
                    .id(("stash-dialog-repo", slot))
                    .h(px(28.))
                    .px_2()
                    .flex()
                    .items_center()
                    .gap_2()
                    .rounded(px(RADIUS_SM))
                    .cursor_pointer()
                    .when(selected, |row| row.bg(ui.list_selected_inactive))
                    .when(!selected, |row| row.hover(move |style| style.bg(ui.hover)))
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.chosen = slot;
                        cx.notify();
                    }))
                    .child(ui::radio(("stash-dialog-radio", slot), selected, ui))
                    .child(
                        div()
                            .font_weight(FontWeight::MEDIUM)
                            .child(entry.name.clone()),
                    )
                    .children(entry.branch.clone().map(|branch| {
                        div()
                            .flex()
                            .items_center()
                            .gap_1()
                            .text_size(px(theme::TEXT_SM))
                            .text_color(ui.violet)
                            .child(icon(IconName::Branch, ui.violet).size(px(12.)))
                            .child(branch)
                    }))
                    .child(div().flex_1())
                    .child(
                        div()
                            .text_size(px(theme::TEXT_SM))
                            .text_color(ui.dim)
                            .child(trn(changes, "{n} change", "{n} changes")),
                    )
            }))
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
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ui = Theme::ui(cx);
        let entry = self.repos.get(self.chosen);
        let subtitle = match (entry, self.repos.len() > 1 && self.paths.is_empty()) {
            (Some(entry), false) => Some(match &entry.branch {
                Some(branch) => format!("{} · {}", entry.name, trf("on {0}", &[branch])),
                None => entry.name.clone(),
            }),
            _ => None,
        };
        let files = (!self.paths.is_empty()).then(|| {
            let mut names: Vec<String> = self
                .paths
                .iter()
                .take(LISTED_FILES)
                .map(|path| path.rsplit('/').next().unwrap_or(path).to_string())
                .collect();
            if self.paths.len() > LISTED_FILES {
                names.push(trf("and {0} more", &[&(self.paths.len() - LISTED_FILES)]));
            }
            format!(
                "{}: {}",
                trn(self.paths.len(), "{n} file", "{n} files"),
                names.join(", ")
            )
        });
        let check = |id: &'static str, label: &'static str, on: bool| {
            div()
                .id(id)
                .flex()
                .items_center()
                .gap_1p5()
                .cursor_pointer()
                .text_size(px(theme::TEXT_SM))
                .text_color(ui.text_muted)
                .hover(move |style| style.text_color(ui.foreground))
                .child(ui::checkbox(
                    SharedString::from(format!("{id}-box")),
                    CheckState::from_bool(on),
                    ui,
                ))
                .child(label)
        };
        ui::popover(ui)
            .key_context("StashDialog")
            .on_action(cx.listener(|this, _: &Confirm, window, cx| this.confirm(window, cx)))
            .on_action(cx.listener(|_, _: &Dismiss, _, cx| cx.emit(DismissEvent)))
            .on_action(cx.listener(|this, _: &NextRepo, _, cx| this.choose(1, cx)))
            .on_action(cx.listener(|this, _: &PreviousRepo, _, cx| this.choose(-1, cx)))
            .w(px(DIALOG_WIDTH))
            .p_4()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_0p5()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(icon(IconName::Stash, ui.text_muted).size(px(15.)))
                            .child(tr("Stash Changes")),
                    )
                    .children(subtitle.map(|subtitle| {
                        div()
                            .text_size(px(theme::TEXT_SM))
                            .text_color(ui.dim)
                            .child(subtitle)
                    }))
                    .children(files.map(|files| {
                        div()
                            .text_size(px(theme::TEXT_SM))
                            .text_color(ui.dim)
                            .truncate()
                            .child(files)
                    })),
            )
            .when(self.repos.len() > 1 && self.paths.is_empty(), |dialog| {
                dialog.child(self.render_repos(cx))
            })
            .child(self.message.clone())
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1p5()
                    .child(
                        check(
                            "stash-dialog-untracked",
                            tr("Include untracked files"),
                            self.include_untracked,
                        )
                        .on_click(cx.listener(
                            |this, _: &ClickEvent, _, cx| {
                                this.include_untracked = !this.include_untracked;
                                cx.notify();
                            },
                        )),
                    )
                    .child(
                        check("stash-dialog-keep-index", tr("Keep index"), self.keep_index)
                            .tooltip(ui::tooltip(
                                tr("Staged changes stay in the working tree too"),
                                None,
                            ))
                            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                                this.keep_index = !this.keep_index;
                                cx.notify();
                            })),
                    ),
            )
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap_2()
                    .child(
                        ui::text_button("stash-dialog-cancel", tr("Cancel"), false, ui)
                            .on_click(cx.listener(|_, _, _, cx| cx.emit(DismissEvent))),
                    )
                    .child(
                        ui::primary_button("stash-dialog-ok", tr("Create Stash"), true, ui)
                            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                                this.confirm(window, cx)
                            })),
                    ),
            )
    }
}
