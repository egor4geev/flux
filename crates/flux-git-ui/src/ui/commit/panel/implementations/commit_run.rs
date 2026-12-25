//! The commit itself.

use crate::api::CommitPanelEvent;
use crate::model::commit::panel::{Included, checkable, merge_commit_problem};
use crate::ui::commit::panel::{CommitPanel, run_commit};
use crate::{CheckState, GitEvent};
use flux_base::i18n::{tr, trf, trn};
use flux_base::notifications::Notification;
use flux_editor::Editor;
use gpui::{App, Context, Entity, EntityId, Task, Window};
use std::collections::HashSet;
use std::path::PathBuf;

impl CommitPanel {
    pub(in crate::ui::commit::panel) fn report(&mut self, event: GitEvent, cx: &mut Context<Self>) {
        self.git.update(cx, |git, cx| git.report(event, cx));
    }

    /// Commits the checked changes of every repository with the message; with `push`, the push
    /// dialog opens after. Open documents of the committed files are saved first.
    pub(in crate::ui::commit::panel) fn commit(
        &mut self,
        push: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.committing {
            return;
        }
        let message = self.message_text(cx);
        if message.trim().is_empty() {
            return self.refuse(tr("Enter a commit message"), window, cx);
        }
        let merging = self.merging_repos(cx);
        let problem = {
            let git = self.git.read(cx);
            let states: Vec<CheckState> = self
                .changes
                .iter()
                .map(|change| git.check_state(change))
                .collect();
            merge_commit_problem(&self.changes, &states, &merging)
        };
        if let Some(problem) = problem {
            return self.refuse(problem, window, cx);
        }
        let (included, editors) = self.included(cx);
        // A merge whose result is HEAD's tree still needs its commit.
        if included.is_empty() && merging.is_empty() && !self.amend {
            return self.refuse(tr("No changes are checked"), window, cx);
        }
        let saves = save_included(&included, editors, cx);
        let bases: Vec<(PathBuf, Task<Option<std::sync::Arc<str>>>)> = included
            .iter()
            .filter(|item| item.partial)
            .map(|item| {
                let path = item.change.path.clone();
                let base = self.git.update(cx, |git, cx| git.base_text(&path, cx));
                (path, base)
            })
            .collect();
        // Wholly committed files leave their Claude changelist: Claude's next edit starts anew.
        let claude_committed: Vec<(EntityId, PathBuf)> = included
            .iter()
            .filter(|item| !item.partial)
            .filter_map(|item| self.claude_file(&item.change))
            .collect();
        self.committing = true;
        self.problem = None;
        cx.notify();
        let amend = self.amend && merging.is_empty();
        cx.spawn_in(window, async move |this, cx| {
            let outcome =
                run_commit(&this, included, merging, saves, bases, message, amend, cx).await;
            this.update(cx, |this, cx| {
                this.committing = false;
                this.committed(outcome, claude_committed, push, cx);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// The commit can't start: why, under the message, and the message has the keys.
    fn refuse(&mut self, problem: &'static str, window: &mut Window, cx: &mut Context<Self>) {
        self.problem = Some(problem);
        self.focus_message(window, cx);
        cx.notify();
    }

    /// The checked changes, as the commit takes them, and the open documents.
    fn included(&self, cx: &App) -> (Vec<Included>, Vec<Entity<Editor>>) {
        let git = self.git.read(cx);
        let included: Vec<Included> = self
            .changes
            .iter()
            .filter(|change| checkable(change))
            .map(|change| (change, git.check_state(change)))
            .filter(|(_, state)| *state != CheckState::Unchecked)
            .map(|(change, state)| Included {
                change: change.clone(),
                partial: state == CheckState::Partial,
                // A rename commits the removal of the old path too.
                orig_relative: change
                    .orig_path
                    .as_deref()
                    .and_then(|orig| git.repos().get(change.repo)?.repo.relative(orig)),
            })
            .collect();
        (included, git.editors())
    }

    /// The commit is over: what is said, and the message goes.
    fn committed(
        &mut self,
        outcome: Result<(usize, String), GitEvent>,
        claude_committed: Vec<(EntityId, PathBuf)>,
        push: bool,
        cx: &mut Context<Self>,
    ) {
        match outcome {
            Ok((count, summary)) => {
                for (session, path) in claude_committed {
                    self.forget_claude_files(session, &[path], cx);
                }
                self.set_message("", cx);
                let amended = std::mem::take(&mut self.amend);
                self.amend_message = None;
                self.merge_message = None;
                // The next commit of the task gets the template again.
                self.template_offered = None;
                self.follow_template(cx);
                let title = match count {
                    // Only the message is new, or the merge changed nothing here.
                    0 if amended => tr("Commit amended").to_string(),
                    0 => tr("Commit created").to_string(),
                    _ => trf("Committed {0}", &[&trn(count, "{n} file", "{n} files")]),
                };
                let notification = Notification::success(title).body(summary);
                self.git.update(cx, |git, cx| git.notify(notification, cx));
                if push {
                    cx.emit(CommitPanelEvent::Push);
                }
            }
            // A commit that didn't happen is an outcome, not a hint: a card.
            Err(GitEvent::Message(message)) => {
                let notification = Notification::warning(message);
                self.git.update(cx, |git, cx| git.notify(notification, cx))
            }
            Err(event) => self.report(event, cx),
        }
    }
}

/// The documents of the committed files are saved first.
fn save_included(
    included: &[Included],
    editors: Vec<Entity<Editor>>,
    cx: &mut Context<CommitPanel>,
) -> Vec<Task<bool>> {
    let paths: HashSet<PathBuf> = included
        .iter()
        .map(|item| item.change.path.clone())
        .collect();
    let to_save: Vec<Entity<Editor>> = editors
        .into_iter()
        .filter(|editor| {
            let document = editor.read(cx).document();
            document.is_modified() && document.path().is_some_and(|path| paths.contains(path))
        })
        .collect();
    to_save
        .into_iter()
        .map(|editor| editor.update(cx, |editor, cx| editor.save(cx)))
        .collect()
}
