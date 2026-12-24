//! The right side of the push window: the files of the commit chosen, and under them the changes of one of them.

use flux_git::FileStatus;
use gpui::prelude::*;
use gpui::{Action, AnyElement, ClickEvent, Context, DismissEvent, FontWeight, Window, div, px};

use crate::actions::OpenSource;
use crate::ui::diff_pane::DiffTarget;
use crate::ui::push::PushDialog;
use crate::ui::push::implementations::push_view::reading;
use crate::ui::rows::{self, FileLine, RowLook};
use crate::{self as git};
use flux_base::components as ui;
use flux_base::i18n::{tr, trn};
use flux_base::icons::IconName;
use flux_base::theme::Theme;
use flux_editor::diff_view::DiffSide;

const HEAD: f32 = 31.;

/// The list over the changes: more files than fit scroll.
const LIST: f32 = 128.;

impl PushDialog {
    /// The files of the commit chosen: a click shows a file's changes below, a double one opens them in a tab.
    pub(in crate::ui::push) fn render_files(&self, cx: &mut Context<Self>) -> AnyElement {
        let ui = Theme::ui(cx);
        let chosen = self
            .selected
            .and_then(|(slot, at)| Some((slot, self.repos.get(slot)?.commits.get(at)?)));
        let Some((_, commit)) = chosen else {
            let title = tr("Select a commit");
            return ui::empty_state(IconName::Commit, title, tr("Its files show up here."), ui)
                .size_full()
                .into_any_element();
        };
        let Some(files) = self.files.get(&commit.oid) else {
            return reading(ui);
        };
        if files.is_empty() {
            return ui::empty_state(IconName::Commit, tr("No changed files"), "", ui)
                .size_full()
                .into_any_element();
        }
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
            let look = RowLook {
                selected: self.file == at,
                focused: false,
            };
            let row = rows::row(("push-file", at), look, ui, cx).on_click(cx.listener(
                move |this, event: &ClickEvent, window, cx| {
                    this.file = at;
                    cx.notify();
                    if event.click_count() == 2 {
                        this.open_file(window, cx);
                    }
                },
            ));
            rows::file(row, line, ui)
        });
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(
                div()
                    .flex_none()
                    .h(px(HEAD))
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
                    .flex_none()
                    .max_h(px(LIST))
                    .px(px(6.))
                    .pb(px(6.))
                    .overflow_y_scroll()
                    .children(rows),
            )
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .border_t_1()
                    .border_color(ui.divider)
                    .child(self.changes.clone()),
            )
            .into_any_element()
    }

    /// The commit's file against its parent; `None` — its files aren't read yet, or it has none.
    fn chosen_file(&self) -> Option<DiffTarget> {
        let (slot, at) = self.selected?;
        let item = self.repos.get(slot)?;
        let oid = &item.commits.get(at)?.oid;
        let (status, path) = self.files.get(oid)?.get(self.file)?;
        let short: String = oid.chars().take(7).collect();
        let side = |rev: String, label: String| DiffSide::Revision {
            rev,
            path: path.clone(),
            label,
        };
        let empty = || DiffSide::Text {
            label: tr("Empty").to_string(),
            text: None,
        };
        let left = match status {
            FileStatus::Added => empty(),
            _ => side(format!("{oid}^"), format!("{short}^")),
        };
        let right = match status {
            FileStatus::Deleted => empty(),
            _ => side(oid.clone(), short.clone()),
        };
        Some(DiffTarget {
            repo: item.index,
            path: item.repo.work_dir.join(path),
            left,
            right,
        })
    }

    /// The pane under the list compares the chosen file.
    pub(in crate::ui::push) fn show_changes(&self, window: &mut Window, cx: &mut Context<Self>) {
        let target = self.chosen_file();
        self.changes
            .update(cx, |changes, cx| changes.show(target, window, cx));
    }

    /// The diff of the chosen file in a tab: the window gives way to it.
    fn open_file(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(target) = self.chosen_file() else {
            return;
        };
        let action = git::OpenCompareDiff {
            repo: target.repo,
            path: target.path,
            left: target.left,
            right: target.right,
        };
        cx.emit(DismissEvent);
        window.defer(cx, move |window, cx| {
            window.dispatch_action(Box::new(action), cx)
        });
    }

    /// "Jump to Source" of the changes: the file opens under this window, which closes.
    pub(in crate::ui::push) fn open_source(
        &mut self,
        action: &OpenSource,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let action = action.boxed_clone();
        cx.emit(DismissEvent);
        window.defer(cx, move |window, cx| window.dispatch_action(action, cx));
    }
}
