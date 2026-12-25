//! What the comparison reads: the commits both ways and the files that differ.

use gpui::Context;

use crate::ui::compare::{CompareDialog, Loading, commit_rows, compared_files, step_commit};

impl CompareDialog {
    pub(in crate::ui::compare) fn load(&mut self, cx: &mut Context<Self>) {
        self.generation += 1;
        self.commits = Loading::Reading;
        self.files_read = Loading::Reading;
        self.rows.clear();
        self.select(None, cx);
        let repo = self.repo;
        self.files
            .update(cx, |files, cx| files.set_files(repo, Vec::new(), cx));
        self.load_files(cx);
        self.load_commits(cx);
        cx.notify();
    }

    fn load_files(&mut self, cx: &mut Context<Self>) {
        let generation = self.generation;
        let (repo, left, right) = (self.repo, self.left.clone(), self.right.clone());
        let files = self.git.update(cx, |git, cx| {
            git.diff_changes(repo, &left, right.as_deref(), cx)
        });
        cx.spawn(async move |this, cx| {
            let files = files.await;
            this.update(cx, |this, cx| {
                if this.generation != generation {
                    return;
                }
                this.files_read = match files {
                    Ok(files) => {
                        let files = compared_files(&left, right.as_deref(), files);
                        this.files
                            .update(cx, |list, cx| list.set_files(repo, files, cx));
                        this.load_counts(cx);
                        Loading::Ready(())
                    }
                    Err(error) => Loading::Failed(error.to_string()),
                };
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// The lines of the files: one call of git, after they are on screen.
    fn load_counts(&mut self, cx: &mut Context<Self>) {
        let generation = self.generation;
        let (left, right) = (self.left.clone(), self.right.clone());
        let counts = self.git.update(cx, |git, cx| {
            git.read(self.repo, cx, move |repo| {
                flux_git::line_counts(repo, &left, right.as_deref())
            })
        });
        cx.spawn(async move |this, cx| {
            let Ok(counts) = counts.await else {
                return;
            };
            this.update(cx, |this, cx| {
                if this.generation == generation {
                    this.files
                        .update(cx, |files, cx| files.set_counts(counts, cx));
                }
            })
            .ok();
        })
        .detach();
    }

    fn load_commits(&mut self, cx: &mut Context<Self>) {
        let Some(right) = self.right.clone() else {
            return;
        };
        let generation = self.generation;
        let commits = self.git.update(cx, |git, cx| {
            git.compare_commits(self.repo, &self.left, &right, cx)
        });
        cx.spawn(async move |this, cx| {
            let commits = commits.await;
            this.update(cx, |this, cx| {
                if this.generation != generation {
                    return;
                }
                match commits {
                    Ok(commits) => {
                        this.rows = commit_rows(commits.0.len(), commits.1.len());
                        this.commits = Loading::Ready(commits);
                        this.select(step_commit(&this.rows, None, 0), cx);
                    }
                    Err(error) => this.commits = Loading::Failed(error.to_string()),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
}
