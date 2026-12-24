//! The drawing of the push window: on the left what goes where and its commits, on the right the files of the commit
//! chosen.

use flux_git::FileStatus;
use gpui::prelude::*;
use gpui::{AnyElement, ClickEvent, Context, DismissEvent, FontWeight, Render, Window, div, px};

use crate::model::push::{age, now_seconds};
use crate::ui::push::{
    Confirm, ConfirmTarget, Dismiss, PushDialog, PushRepo, SelectNext, SelectPrevious, note,
};
use crate::ui::rows::{self, CommitLine, FileLine, RowLook};
use crate::{self as git, CheckState};
use flux_base::components::{self as ui, RADIUS_SM};
use flux_base::i18n::{tr, trn};
use flux_base::icons::{IconName, icon};
use flux_base::sheet::{self, Sheet, SheetButton};
use flux_base::theme::{Theme, UiColors};
use flux_editor::diff_view::DiffSide;

const HEIGHT: f32 = 400.;

/// What the dialog has besides them: its title, margins and buttons.
const AROUND: f32 = 135.;

const LEFT: f32 = 412.;

const TARGET: f32 = 40.;

const FILES_HEAD: f32 = 31.;

impl PushDialog {
    /// "feature → origin / feature": the remote changes with a click, the branch on the server is a field.
    fn render_target(&self, slot: usize, item: &PushRepo, cx: &mut Context<Self>) -> AnyElement {
        let ui = Theme::ui(cx);
        let several = self.repos.len() > 1;
        let pushable = item.pushable(cx);
        let state = CheckState::from_bool(item.checked && pushable);
        let head = div()
            .flex_none()
            .h(px(TARGET))
            .px(px(11.))
            .flex()
            .items_center()
            .gap(px(6.))
            .overflow_hidden()
            .whitespace_nowrap()
            .text_size(px(12.5))
            .border_b_1()
            .border_color(ui.divider)
            .when(several && pushable, |row| {
                let check = ui::checkbox(("push-repo", slot), state, ui);
                row.child(
                    check.on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        if let Some(item) = this.repos.get_mut(slot) {
                            item.checked = !item.checked;
                        }
                        cx.notify();
                    })),
                )
            })
            .when(several, |row| {
                row.child(
                    div()
                        .flex_none()
                        .max_w(px(90.))
                        .truncate()
                        .text_color(ui.text_muted)
                        .child(item.name.clone()),
                )
            })
            .child(
                div()
                    .min_w(px(40.))
                    .flex_shrink()
                    .truncate()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(
                        item.branch
                            .clone()
                            .unwrap_or_else(|| tr("detached HEAD").into()),
                    ),
            );
        if item.branch.is_none() || (item.remote_name().is_none() && !item.loading) {
            return head.into_any_element();
        }
        let several_remotes = item.remotes.len() > 1;
        let remote = div()
            .id(("push-remote", slot))
            .flex_none()
            .h(px(24.))
            .px(px(5.))
            .flex()
            .items_center()
            .gap(px(3.))
            .rounded(px(RADIUS_SM))
            .text_color(ui.accent_text)
            .child(item.remote_name().unwrap_or("…").to_string())
            .when(several_remotes, |chip| {
                chip.cursor_pointer()
                    .hover(move |style| style.bg(ui.hover))
                    .tooltip(ui::tooltip(tr("Another remote"), None))
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        this.next_remote(slot, window, cx)
                    }))
                    .child(icon(IconName::ChevronDown, ui.text_muted).size(px(11.)))
            });
        let target = div()
            .key_context("PushTarget")
            .flex_1()
            .min_w(px(110.))
            .on_action(
                cx.listener(|this, _: &ConfirmTarget, window, _| window.focus(&this.focus_handle)),
            )
            .child(item.target.clone());
        head.child(
            icon(IconName::ArrowRight, ui.text_muted)
                .size(px(13.))
                .flex_none(),
        )
        .child(remote)
        .child(div().flex_none().text_color(ui.text_muted).child("/"))
        .child(target)
        .when(!item.exists && !item.loading, |row| {
            row.child(ui::tag(tr("New"), ui).flex_none())
        })
        .into_any_element()
    }

    /// The commits of a repository, or why there are none.
    fn render_commits(&self, slot: usize, item: &PushRepo, cx: &mut Context<Self>) -> AnyElement {
        let ui = Theme::ui(cx);
        if item.loading {
            return reading(ui);
        }
        if let Some(error) = &item.error {
            return note(error.clone(), ui)
                .text_color(ui.error)
                .into_any_element();
        }
        if item.commits.is_empty() {
            return nothing(item, self.repos.len() == 1, ui);
        }
        let now = now_seconds();
        let commits = item.commits.iter().enumerate().map(|(at, commit)| {
            let look = RowLook {
                selected: self.selected == Some((slot, at)),
                focused: true,
            };
            let line = CommitLine {
                short: "".into(),
                summary: commit.summary.clone().into(),
                author: None,
                age: Some(age(now, commit.time).into()),
            };
            let row = rows::row(("push-commit", slot * 10_000 + at), look, ui, cx).on_click(
                cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.selected = Some((slot, at));
                    this.load_files(cx);
                    cx.notify();
                }),
            );
            rows::commit(row, &line, ui)
        });
        div()
            .p(px(6.))
            .flex()
            .flex_col()
            .children(commits)
            .into_any_element()
    }

    fn render_repo(&self, slot: usize, cx: &mut Context<Self>) -> AnyElement {
        let item = &self.repos[slot];
        let state = usize::from(item.loading) + 2 * usize::from(item.commits.is_empty());
        // Read, the commits fade in.
        let body = flux_base::motion::Appear::fade().apply(
            ("push-body-state", slot * 4 + state),
            div()
                .when(self.repos.len() == 1, |body| body.flex_1().min_h_0())
                .child(self.render_commits(slot, item, cx)),
        );
        div()
            .when(self.repos.len() == 1, |repo| repo.min_h_full())
            .flex()
            .flex_col()
            .child(self.render_target(slot, item, cx))
            .child(body)
            .into_any_element()
    }

    /// The files of the commit chosen; a double click opens a file's diff in a tab.
    fn render_files(&self, cx: &mut Context<Self>) -> AnyElement {
        let ui = Theme::ui(cx);
        let chosen = self
            .selected
            .and_then(|(slot, at)| Some((slot, self.repos.get(slot)?.commits.get(at)?)));
        let Some((slot, commit)) = chosen else {
            let title = tr("Select a commit");
            return ui::empty_state(IconName::Commit, title, tr("Its files show up here."), ui)
                .size_full()
                .into_any_element();
        };
        let Some(files) = self.files.get(&commit.oid) else {
            return reading(ui);
        };
        let counts = self.counts.get(&commit.oid);
        let rows = files.iter().enumerate().map(|(at, (status, path))| {
            let (dir, name) = match path.rsplit_once('/') {
                Some((dir, name)) => (Some(dir.to_string()), name.to_string()),
                None => (None, path.clone()),
            };
            let line = FileLine {
                name: name.into(),
                dir: dir.map(Into::into),
                status: *status,
                indent: 0,
                check: None,
                stats: counts.and_then(|counts| counts.get(path).copied()),
            };
            let (oid, path, status) = (commit.oid.clone(), path.clone(), *status);
            let row = rows::row(("push-file", at), RowLook::default(), ui, cx).on_click(
                cx.listener(move |this, event: &ClickEvent, window, cx| {
                    if event.click_count() == 2 {
                        this.open_file(slot, &oid, &path, status, window, cx);
                    }
                }),
            );
            rows::file(row, line, ui)
        });
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(
                div()
                    .flex_none()
                    .h(px(FILES_HEAD))
                    .px(px(14.))
                    .flex()
                    .items_center()
                    .text_size(px(12.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(ui.text_soft)
                    .child(trn(files.len(), "{n} file", "{n} files")),
            )
            .child(
                div()
                    .id("push-files")
                    .flex_1()
                    .min_h_0()
                    .px(px(6.))
                    .pb(px(6.))
                    .overflow_y_scroll()
                    .children(rows),
            )
            .into_any_element()
    }

    /// The diff of a commit's file against its parent, in a tab: the window gives way to it.
    fn open_file(
        &mut self,
        slot: usize,
        oid: &str,
        path: &str,
        status: FileStatus,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(item) = self.repos.get(slot) else {
            return;
        };
        let short: String = oid.chars().take(7).collect();
        let side = |rev: String, label: String| DiffSide::Revision {
            rev,
            path: path.to_string(),
            label,
        };
        let left = match status {
            FileStatus::Added => DiffSide::Text {
                label: tr("Empty").to_string(),
                text: None,
            },
            _ => side(format!("{oid}^"), format!("{short}^")),
        };
        let action = git::OpenCompareDiff {
            repo: item.index,
            path: item.repo.work_dir.join(path),
            left,
            right: side(oid.to_string(), short.clone()),
        };
        cx.emit(DismissEvent);
        window.defer(cx, move |window, cx| {
            window.dispatch_action(Box::new(action), cx)
        });
    }
}

/// A list on its way.
fn reading(ui: UiColors) -> AnyElement {
    div()
        .px(px(14.))
        .py(px(10.))
        .flex()
        .flex_col()
        .gap(px(15.))
        .children([210., 160., 250.].map(|width| ui::skeleton(width, ui)))
        .into_any_element()
}

/// Why a repository has nothing to send; `alone` — it is the only one, and there is room to say it large.
fn nothing(item: &PushRepo, alone: bool, ui: UiColors) -> AnyElement {
    let (glyph, title, detail) = if item.branch.is_none() {
        (
            IconName::Warning,
            tr("HEAD is detached"),
            tr("Check out a branch or create a new one to push the commits."),
        )
    } else if item.remotes.is_empty() {
        (
            IconName::Push,
            tr("No remotes"),
            tr("Add one: git remote add origin <address>."),
        )
    } else if item.exists {
        (
            IconName::CheckCircle,
            tr("Nothing to push"),
            tr("Everything is on the server already."),
        )
    } else {
        (
            IconName::Branch,
            tr("A new branch without commits of its own"),
            tr("Push creates it on the server."),
        )
    };
    match alone {
        true => ui::empty_state(glyph, title, detail, ui)
            .w_full()
            .into_any_element(),
        false => note(title, ui).into_any_element(),
    }
}

impl Render for PushDialog {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ui = Theme::ui(cx);
        let can_push = self.can_push(cx);
        let room = ui::dialog_height(f32::MAX, window) - AROUND;
        let repos: Vec<_> = (0..self.repos.len())
            .map(|slot| self.render_repo(slot, cx))
            .collect();
        let panes = div()
            .w_full()
            .h(px(HEIGHT.min(room.max(160.))))
            .flex()
            .rounded(px(10.))
            .border_1()
            .border_color(ui.divider)
            .bg(ui.island)
            .overflow_hidden()
            .child(
                div()
                    .id("push-commits")
                    .flex_shrink()
                    .w(px(LEFT))
                    .min_w(px(200.))
                    .h_full()
                    .border_r_1()
                    .border_color(ui.divider)
                    .overflow_y_scroll()
                    .children(repos),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .child(self.render_files(cx)),
            );
        let tags = sheet::check("push-tags", tr("Push tags"), None, self.tags, ui).on_click(
            cx.listener(|this, _: &ClickEvent, _, cx| {
                this.tags = !this.tags;
                cx.notify();
            }),
        );
        Sheet::new(IconName::Push, tr("Push"))
            .width(sheet::WIDE)
            .keys("PushDialog", &self.focus_handle)
            .child(panes)
            .aside(tags)
            .cancel(
                tr("Cancel"),
                cx.listener(|_, _, _, cx| cx.emit(DismissEvent)),
            )
            .button(
                SheetButton::new(
                    tr("Force Push…"),
                    cx.listener(|this, _: &ClickEvent, window, cx| this.push(true, window, cx)),
                )
                .enabled(can_push),
            )
            .button(
                SheetButton::main(
                    tr("Push"),
                    cx.listener(|this, _: &ClickEvent, window, cx| this.push(false, window, cx)),
                )
                .enabled(can_push),
            )
            .draw(window, cx)
            .on_action(cx.listener(|this, _: &Confirm, window, cx| this.push(false, window, cx)))
            .on_action(cx.listener(|_, _: &Dismiss, _, cx| cx.emit(DismissEvent)))
            .on_action(cx.listener(|this, _: &SelectNext, _, cx| this.move_selection(1, cx)))
            .on_action(cx.listener(|this, _: &SelectPrevious, _, cx| this.move_selection(-1, cx)))
    }
}
