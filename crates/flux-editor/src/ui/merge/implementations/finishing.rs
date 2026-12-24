//! The ways out: the result written, one side taken whole, everything dropped.

use gpui::{App, Context, Task, Window};

use crate::api::MergeViewEvent;
use crate::file_mtime;
use crate::model::merge::{Side, file_text};
use crate::repository::GitStore;
use crate::ui::merge::{MergeView, State};
use flux_base::dialog::Dialog;
use flux_base::i18n::{tr, trf, trn};

impl MergeView {
    /// Something was decided and isn't applied: closing asks.
    pub fn is_modified(&self, cx: &App) -> bool {
        match &self.state {
            State::Ready(panes) => {
                let text = panes.result.read(cx).document.text();
                panes.model.touched(text)
            }
            _ => false,
        }
    }

    /// Before the window closes: a result that isn't applied is asked about; `true` — close.
    pub fn confirm_close(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Task<bool> {
        if !self.is_modified(cx) {
            return Task::ready(true);
        }
        if self.asking {
            return Task::ready(false);
        }
        let question = Dialog::warning(tr("Discard the merge result?"))
            .message(trf(
                "The conflict in the file {0} will remain.",
                &[&self.title()],
            ))
            .danger(tr("Discard"))
            .cancel(tr("Cancel"));
        self.ask(question, window, cx)
    }

    /// One question at a time; `true` — its first button.
    fn ask(&mut self, question: Dialog, window: &mut Window, cx: &mut Context<Self>) -> Task<bool> {
        self.asking = true;
        let answer = question.show(window, cx);
        cx.spawn(async move |this, cx| {
            let yes = answer.await == Some(0);
            this.update(cx, |this, _| this.asking = false).ok();
            yes
        })
    }

    /// Leaves with `event`, once what was decided may go.
    pub(in crate::ui::merge) fn leave(
        &mut self,
        event: MergeViewEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.asking || self.finishing {
            return;
        }
        let confirm = self.confirm_close(window, cx);
        cx.spawn(async move |this, cx| {
            if confirm.await {
                this.update(cx, |_, cx| cx.emit(event)).ok();
            }
        })
        .detach();
    }

    /// Apply: with blocks left, asks first; then the result is written and the file marked resolved.
    pub(in crate::ui::merge) fn apply(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let State::Ready(panes) = &self.state else {
            return;
        };
        if self.asking || self.finishing {
            return;
        }
        let left = panes.model.unresolved();
        let mut questions = Vec::new();
        if left > 0 {
            let detail = trn(
                left,
                "{n} change is left without a decision.",
                "{n} changes are left without a decision.",
            );
            questions.push(
                Dialog::warning(tr("Save the result?"))
                    .message(detail)
                    .primary(tr("Save"))
                    .cancel(tr("Cancel")),
            );
        }
        if file_mtime(&self.path) != self.written {
            let detail = trf(
                "{0} changed on disk while the merge was open.",
                &[&self.title()],
            );
            questions.push(
                Dialog::warning(tr("Overwrite the file?"))
                    .message(detail)
                    .danger(tr("Overwrite"))
                    .cancel(tr("Cancel")),
            );
        }
        cx.spawn_in(window, async move |this, cx| {
            for question in questions {
                let answer = this.update_in(cx, |this, window, cx| this.ask(question, window, cx));
                let Ok(answer) = answer else { return };
                if !answer.await {
                    return;
                }
            }
            this.update_in(cx, |this, window, cx| this.write(window, cx))
                .ok();
        })
        .detach();
    }

    /// Writes the result (with the file's line endings) and marks the file resolved.
    fn write(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (State::Ready(panes), Some(relative)) = (&self.state, self.relative.clone()) else {
            return;
        };
        let text = file_text(
            &panes.result.read(cx).document.text().to_string(),
            panes.crlf,
        );
        self.finish(
            move |git, repo, cx| git.mark_resolved(repo, &relative, Some(text.into_bytes()), cx),
            window,
            cx,
        );
    }

    /// The whole file from one side: all there is to do with one that a side deleted, or a binary one.
    pub(in crate::ui::merge) fn accept(
        &mut self,
        side: Side,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(relative) = self.relative.clone() else {
            return;
        };
        self.finish(
            move |git, repo, cx| git.accept_side(repo, vec![relative], side.conflict_side(), cx),
            window,
            cx,
        );
    }

    /// Runs what resolves the file; on success the window goes, and the workspace says what is next.
    fn finish(
        &mut self,
        resolve: impl FnOnce(
            &mut GitStore,
            usize,
            &mut Context<GitStore>,
        ) -> Task<Result<(), flux_git::GitError>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.finishing {
            return;
        }
        let repo = self.repo;
        self.finishing = true;
        cx.notify();
        let last = self
            .git
            .read(cx)
            .conflicts()
            .iter()
            .all(|change| change.repo != repo || change.path == self.key);
        let task = self.git.update(cx, |git, cx| resolve(git, repo, cx));
        let git = self.git.clone();
        cx.spawn_in(window, async move |this, cx| {
            let result = task.await;
            this.update_in(cx, |this, _, cx| {
                this.finishing = false;
                match result {
                    Ok(()) => {
                        let note = trf("Resolved: {0}", &[&this.title()]);
                        cx.emit(MergeViewEvent::Resolved {
                            repo,
                            path: this.key.clone(),
                            last,
                            note,
                        });
                    }
                    Err(err) => git.update(cx, |git, cx| {
                        git.notify_error(tr("Couldn't resolve the conflict"), &err, cx)
                    }),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
}
