//! The conflicted files selected: the merge tool, a side taken whole.

use crate::Change;
use crate::model::commit::panel::file_name;
use crate::ui::commit::panel::{CommitPanel, MergeFile, open_conflict};
use flux_base::i18n::{tr, trf, trn};
use flux_base::notifications::Notification;
use flux_git::{ConflictSide, FileStatus};
use gpui::{Context, Window};

impl CommitPanel {
    /// The conflicted files under the selected row.
    pub(in crate::ui::commit::panel) fn selected_conflicts(&self) -> Vec<Change> {
        self.selected_row()
            .map(|row| {
                row.files
                    .iter()
                    .filter_map(|&index| self.changes.get(index))
                    .filter(|change| change.status == FileStatus::Conflicted)
                    .cloned()
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Merge…: the merge tool for the selected conflicted file.
    pub(in crate::ui::commit::panel) fn merge_file(
        &mut self,
        _: &MergeFile,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(change) = self.selected_file().cloned()
            && change.status == FileStatus::Conflicted
        {
            open_conflict(&change, window, cx);
        }
    }

    /// Accept Yours / Accept Theirs: the selected conflicted files take one side whole.
    pub(in crate::ui::commit::panel) fn accept(
        &mut self,
        side: ConflictSide,
        cx: &mut Context<Self>,
    ) {
        let conflicts = self.selected_conflicts();
        let Some(first) = conflicts.first() else {
            return;
        };
        let repo = first.repo;
        let paths: Vec<String> = conflicts
            .iter()
            .filter(|change| change.repo == repo)
            .map(|change| change.relative.clone())
            .collect();
        let count = paths.len();
        let name = file_name(&first.path);
        let git = self.git.clone();
        let task = git.update(cx, |git, cx| git.accept_side(repo, paths, side, cx));
        cx.spawn(async move |_, cx| {
            let result = task.await;
            git.update(cx, |git, cx| match result {
                Ok(()) => {
                    let what = match count {
                        1 => name,
                        _ => trn(count, "{n} file", "{n} files"),
                    };
                    let message = match side {
                        ConflictSide::Ours => trf("Resolved {0}: kept yours", &[&what]),
                        ConflictSide::Theirs => trf("Resolved {0}: took theirs", &[&what]),
                    };
                    git.notify(Notification::success(message), cx)
                }
                Err(err) => git.notify_error(tr("Couldn't resolve the conflict"), &err, cx),
            })
            .ok();
        })
        .detach();
    }
}
