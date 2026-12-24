use std::collections::HashSet;
use std::sync::Arc;
use std::time::{Duration, Instant};

use flux_git::Stash;
use gpui::prelude::*;
use gpui::{Context, Window};

use crate::model::stash::{
    RepoStashes, StashFiles, StashKey, StashRowKind, build_rows, rows_under,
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
        // What is gone is forgotten; an open stash gets its files.
        let alive: HashSet<(usize, String)> = self
            .lists
            .iter()
            .flat_map(|(repo, _, stashes)| {
                stashes.iter().map(move |stash| (*repo, stash.oid.clone()))
            })
            .collect();
        self.expanded.retain(|id| alive.contains(id));
        self.files.retain(|id, _| alive.contains(id));
        for id in self.expanded.clone() {
            self.load_files(id, cx);
        }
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

    pub(in crate::ui::stash) fn load_files(&mut self, id: (usize, String), cx: &mut Context<Self>) {
        if self.files.contains_key(&id) {
            return;
        }
        self.files.insert(id.clone(), StashFiles::Loading);
        let (repo, oid) = id.clone();
        let read = self
            .git
            .update(cx, |git, cx| git.stash_changes(repo, &oid, cx));
        cx.spawn(async move |this, cx| {
            let result = read.await;
            this.update(cx, |this, cx| {
                let files = match result {
                    Ok(files) => StashFiles::Loaded(files),
                    Err(err) => StashFiles::Failed(err.to_string()),
                };
                this.files.insert(id, files);
                this.rebuild(cx);
            })
            .ok();
        })
        .detach();
    }

    pub(in crate::ui::stash) fn rebuild(&mut self, cx: &mut Context<Self>) {
        let was_empty = self.rows.is_empty();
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
        self.rows = build_rows(
            &repos,
            several,
            &self.expanded,
            &self.collapsed,
            &self.files,
        );
        let (rows, files) = (&self.rows, &self.files);
        self.disclosure.rows_changed(|key| {
            let range = rows_under(rows, key)?;
            // A stash's files still being read: the note in their place just shows, the files
            // unfold when they come.
            let reading = matches!(key, StashKey::Stash(repo, oid)
                if matches!(files.get(&(*repo, oid.clone())), None | Some(StashFiles::Loading)));
            Some(if reading {
                range.start..range.start
            } else {
                range
            })
        });
        // A selected row that went away: its stash, else its repository's first row.
        if self.selected_index().is_none() {
            self.selected = match self.selected.take() {
                Some(StashKey::File(repo, oid, _) | StashKey::Note(repo, oid)) => {
                    let key = StashKey::Stash(repo, oid);
                    self.rows
                        .iter()
                        .any(|row| row.key == key)
                        .then_some(key)
                        .or_else(|| self.first_row_of(repo))
                }
                Some(StashKey::Stash(repo, _) | StashKey::Repo(repo)) => self.first_row_of(repo),
                // The list has just come: its newest stash is selected, Apply and Pop are ready.
                None if was_empty => self
                    .rows
                    .iter()
                    .find(|row| matches!(row.kind, StashRowKind::Stash(_)))
                    .map(|row| row.key.clone()),
                None => None,
            };
        }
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
