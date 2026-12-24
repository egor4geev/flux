use std::collections::HashSet;
use std::sync::Arc;
use std::time::{Duration, Instant};

use flux_git::Stash;
use gpui::{Context, Window};

use crate::model::stash::{
    RepoStashes, StashFiles, StashKey, StashRowKind, build_rows, rows_under, stashed_files,
};
use crate::ui::stash::{Refresh, StashPanel};
use flux_base::motion::{self};

/// Rows arriving together unfold one after another, this far apart, at most [`ARRIVAL_CAP`] rows'
/// worth.
const ARRIVAL_STEP: Duration = Duration::from_millis(16);

const ARRIVAL_CAP: usize = 12;

impl StashPanel {
    /// Takes the stashes from the hub (the first call for a repository starts reading them).
    pub(in crate::ui::stash) fn reload(&mut self, cx: &mut Context<Self>) {
        if !self.active {
            return;
        }
        let count = self.git.read(cx).repos().len();
        type Read = (usize, String, Option<Arc<Vec<Stash>>>);
        let lists: Vec<Read> = self.git.update(cx, |git, cx| {
            (0..count)
                .map(|repo| (repo, git.repo_name(repo), git.stashes(repo, cx)))
                .collect()
        });
        self.loading = lists.iter().any(|(_, _, stashes)| stashes.is_none());
        self.lists = lists
            .into_iter()
            .map(|(repo, name, stashes)| (repo, name, stashes.unwrap_or_default()))
            .collect();
        // What wasn't there before (a new stash) unfolds as it arrives — not the first read.
        let before = (self.read_once && motion::enabled()).then(|| {
            self.rows
                .iter()
                .map(|row| row.key.clone())
                .collect::<HashSet<_>>()
        });
        self.rebuild(cx);
        self.read_once |= !self.loading;
        self.arrivals
            .retain(|_, since| motion::running(*since, motion::SMOOTH));
        let Some(before) = before else {
            return;
        };
        let now = Instant::now();
        let arrived = self.rows.iter().filter(|row| !before.contains(&row.key));
        for (index, row) in arrived.enumerate() {
            let delay = motion::stagger(index, ARRIVAL_STEP, ARRIVAL_CAP);
            self.arrivals.insert(row.key.clone(), now + delay);
        }
    }

    /// The files of the selected stash, when it is another one than they are of.
    pub(in crate::ui::stash) fn follow_selection(&mut self, cx: &mut Context<Self>) {
        let selected = self.selected_stash();
        let id = selected
            .as_ref()
            .map(|(repo, stash)| (*repo, stash.oid.clone()));
        if id == self.shown {
            return;
        }
        self.shown = id;
        let Some((repo, stash)) = selected else {
            self.files
                .update(cx, |files, cx| files.set_files(0, Vec::new(), cx));
            return;
        };
        self.files_read = StashFiles::Loading;
        let read = self
            .git
            .update(cx, |git, cx| git.stash_changes(repo, &stash.oid, cx));
        cx.spawn(async move |this, cx| {
            let result = read.await;
            this.update(cx, |this, cx| {
                // Another stash may be selected meanwhile.
                if this.shown.as_ref() != Some(&(repo, stash.oid.clone())) {
                    return;
                }
                let files = match result {
                    Ok(files) => {
                        this.files_read = StashFiles::Ready;
                        stashed_files(&stash, files)
                    }
                    Err(error) => {
                        this.files_read = StashFiles::Failed(error.to_string());
                        Vec::new()
                    }
                };
                this.files
                    .update(cx, |list, cx| list.set_files(repo, files, cx));
                this.load_counts(repo, stash.oid, cx);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// The lines of the files, after they are on screen.
    fn load_counts(&mut self, repo: usize, oid: String, cx: &mut Context<Self>) {
        let stash = oid.clone();
        let counts = self.git.update(cx, |git, cx| {
            git.read(repo, cx, move |repo| {
                flux_git::stash_line_counts(repo, &stash)
            })
        });
        cx.spawn(async move |this, cx| {
            let Ok(counts) = counts.await else {
                return;
            };
            this.update(cx, |this, cx| {
                if this.shown == Some((repo, oid)) {
                    this.files
                        .update(cx, |files, cx| files.set_counts(counts, cx));
                }
            })
            .ok();
        })
        .detach();
    }

    pub(in crate::ui::stash) fn rebuild(&mut self, cx: &mut Context<Self>) {
        let repos: Vec<RepoStashes> = self
            .lists
            .iter()
            .map(|(repo, name, stashes)| RepoStashes {
                repo: *repo,
                name: name.clone(),
                stashes,
            })
            .collect();
        let several = self.lists.len() > 1;
        self.rows = build_rows(&repos, several, &self.collapsed);
        let rows = &self.rows;
        self.disclosure.rows_changed(|key| rows_under(rows, key));
        // A selected row that went away: its repository's first stash, or any other.
        if self.selected_index().is_none() {
            let repo = match self.selected.take() {
                Some(StashKey::Stash(repo, _) | StashKey::Repo(repo)) => Some(repo),
                None => None,
            };
            self.selected = repo.and_then(|repo| self.first_row_of(repo)).or_else(|| {
                self.rows
                    .iter()
                    .find(|row| matches!(row.kind, StashRowKind::Stash(_)))
                    .map(|row| row.key.clone())
            });
        }
        self.follow_selection(cx);
        cx.notify();
    }

    pub(in crate::ui::stash) fn first_row_of(&self, repo: usize) -> Option<StashKey> {
        self.rows
            .iter()
            .find(|row| row.repo() == repo && matches!(row.kind, StashRowKind::Stash(_)))
            .map(|row| row.key.clone())
    }

    /// Re-reads every repository's stashes.
    pub(in crate::ui::stash) fn refresh(
        &mut self,
        _: &Refresh,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let count = self.git.read(cx).repos().len();
        self.git.update(cx, |git, cx| {
            for repo in 0..count {
                git.reload_stashes(repo, cx);
            }
        });
    }
}
