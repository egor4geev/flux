//! A file's history: two-line rows on the left, the diff of the file in the commit under the cursor on the right.

use flux_git::FileStatus;
use gpui::prelude::*;
use gpui::{Context, Div, Stateful, Window, div, px};

use crate::model::log::view::{LogColumns, history_sides};
use crate::ui::diff_pane::DiffTarget;
use crate::ui::log::view::GitLogView;
use crate::ui::rows::{self, CommitText};
use flux_base::components as ui;
use flux_base::i18n::{tr, trf};
use flux_base::icons::IconName;
use flux_base::theme::{self, Theme};

/// The list's share of the view, and its limits.
const SHARE: f32 = 0.36;
const LEAST: f32 = 220.;
const MOST: f32 = 400.;

impl GitLogView {
    pub(in crate::ui::log::view) fn render_history(
        &self,
        columns: LogColumns,
        focused: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let ui = Theme::ui(cx);
        let width = (self.width.get() * SHARE).clamp(LEAST, MOST);
        let body = div().size_full().flex();
        if self.commits.is_empty() {
            return body.child(self.render_list(columns, focused, cx));
        }
        let hint = ui::empty_state(IconName::History, tr("Select a commit"), "", ui);
        let shown = self.history_target(cx).is_some();
        body.child(
            div()
                .flex_none()
                .w(px(width))
                .h_full()
                .border_r_1()
                .border_color(ui.divider)
                .child(self.render_list(columns, focused, cx)),
        )
        .child(div().flex_1().min_w_0().h_full().map(|pane| match shown {
            true => pane.child(self.diff.clone()),
            false => pane.child(hint.size_full()),
        }))
    }

    /// "message / hash · author · date" and the letter of what the commit did to the file.
    pub(in crate::ui::log::view) fn fill_history_row(
        &self,
        row: Stateful<Div>,
        index: usize,
        now: i64,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let commit = &self.commits[index];
        let revision = self.revisions.get(index);
        let status = revision.map_or(FileStatus::Modified, |revision| revision.status);
        // Under another name in this commit: which one.
        let renamed = revision
            .and_then(|revision| revision.orig_path.as_ref())
            .map(|old| trf("← {0}", &[old]));
        let text = CommitText {
            short: commit.short(),
            summary: &commit.summary,
            author: &commit.author,
            time: commit.author_time,
        };
        rows::commit_lines(row, text, renamed, now, Theme::ui(cx))
            .child(rows::status_mark(status, Theme::ui(cx)))
            .font_family(theme::ui_font())
    }

    /// The diff of the file in the commit under the cursor.
    pub(in crate::ui::log::view) fn history_target(&self, cx: &gpui::App) -> Option<DiffTarget> {
        let index = self.cursor.filter(|index| self.selected.contains(index))?;
        let (commit, revision) = (self.commits.get(index)?, self.revisions.get(index)?);
        let entry = self.git.read(cx).repos().get(self.repo)?;
        let path = entry.repo.absolute(self.scope.path()?);
        let (left, right) = history_sides(commit, revision);
        Some(DiffTarget {
            repo: self.repo,
            path,
            left,
            right,
        })
    }

    /// The diff follows the cursor of the list.
    pub(in crate::ui::log::view) fn follow_history(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.scope.path().is_some() {
            let target = self.history_target(cx);
            self.diff
                .update(cx, |diff, cx| diff.show(target, window, cx));
        }
    }
}
