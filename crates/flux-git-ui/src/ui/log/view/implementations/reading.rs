use std::sync::Arc;
use std::time::{Duration, Instant};

use flux_git::{FileRevision, GitError, LogCommit};
use gpui::{Context, point, px};

use crate::graph::GraphLayout;
use crate::model::log::view::{LogScope, Reach, commit_labels, moved_rows, new_commits};
use crate::services::log::view as log_services;
use crate::ui::log::view::{GitLogView, Stale};
use flux_base::motion::{self};

/// Commits read at a time.
const PAGE: usize = 1000;

/// Ref changes are coalesced for this long before the log is read again.
const REFRESH_DELAY: Duration = Duration::from_millis(150);

/// A reading that keeps the rows on screen says "Reading…" only once it has taken this long.
const QUIET_READING: Duration = Duration::from_millis(600);

/// The new commits of a reading unfold one after another, this far apart, at most [`ARRIVAL_CAP`]
/// rows' worth (as a folder's rows do, `motion::Disclosure`).
const ARRIVAL_STEP: Duration = Duration::from_millis(16);

const ARRIVAL_CAP: usize = 12;

impl GitLogView {
    /// Reads the log again from its start, keeping the selected commits selected; the rows go
    /// until the new ones come ("Reading…") — another repository, a commit to show past the
    /// filters, nothing on screen to keep.
    pub(in crate::ui::log::view) fn reload(&mut self, cx: &mut Context<Self>) {
        // Rows are gone while a reading runs: the commits it is to select again stay.
        if !self.commits.is_empty() {
            self.reselect = self
                .selected
                .iter()
                .filter_map(|index| self.commits.get(*index))
                .map(|commit| commit.oid.clone())
                .collect();
        }
        self.generation += 1;
        self.commits.clear();
        self.revisions.clear();
        self.graph = GraphLayout::new();
        self.reach = Reach::from_head(self.head.as_deref());
        self.selected.clear();
        self.cursor = None;
        self.anchor = None;
        self.stale = None;
        self.quiet_task = None;
        self.arrivals.clear();
        self.exhausted = false;
        self.error = None;
        self.loading = false;
        self.load_page(cx);
    }

    /// Reads the log again from its start (the refs changed, Refresh) keeping the rows on screen
    /// until the new ones come: they replace the rows at once ([`GitLogView::replace_rows`]), the
    /// view staying on its commits.
    pub(in crate::ui::log::view) fn refresh(&mut self, cx: &mut Context<Self>) {
        // A reading for another filter that is still running stays one.
        let top = self.stale.is_some_and(|stale| stale.top);
        self.read_again(top, cx);
    }

    /// Reads the log for another filter keeping the rows on screen until its first page comes (no
    /// empty list, no "Reading…" for a quick reading): the page replaces them, shown from its top.
    pub(in crate::ui::log::view) fn refilter(&mut self, cx: &mut Context<Self>) {
        self.read_again(true, cx);
    }

    /// [`GitLogView::refresh`] (`top` false: as many rows as there are) or
    /// [`GitLogView::refilter`] (a page, shown from its top).
    pub(in crate::ui::log::view) fn read_again(&mut self, top: bool, cx: &mut Context<Self>) {
        if self.commits.is_empty() {
            return self.reload(cx);
        }
        self.generation += 1;
        let since = self.stale.map_or_else(Instant::now, |stale| stale.since);
        let limit = if top {
            PAGE
        } else {
            self.commits.len().max(PAGE)
        };
        self.stale = Some(Stale { since, limit, top });
        self.exhausted = false;
        self.error = None;
        self.loading = false;
        self.load_page(cx);
        let wait = QUIET_READING.saturating_sub(since.elapsed());
        self.quiet_task = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(wait).await;
            this.update(cx, |_, cx| cx.notify()).ok();
        }));
    }

    /// The filter bar says "Reading…": a page is being read — quietly for a while when the rows
    /// stay on screen.
    pub(in crate::ui::log::view) fn reading_shown(&self) -> bool {
        self.loading
            && self
                .stale
                .is_none_or(|stale| stale.since.elapsed() >= QUIET_READING)
    }

    /// Reads the next page in the background (the first one again, as many rows as there are, when
    /// it is to replace the rows).
    pub(in crate::ui::log::view) fn load_page(&mut self, cx: &mut Context<Self>) {
        if self.loading || self.exhausted {
            return;
        }
        self.loading = true;
        let generation = self.generation;
        let (skip, limit) = match self.stale {
            Some(stale) => (0, stale.limit),
            None => (self.commits.len(), PAGE),
        };
        let scope = self.scope.clone();
        let filter = self.filter.clone();
        let repo = self.repo;
        let read = self.git.update(cx, |git, cx| {
            git.read(repo, cx, move |repo| {
                log_services::read_page(repo, &scope, &filter, skip, limit)
            })
        });
        self.load_task = Some(cx.spawn(async move |this, cx| {
            let result = read.await;
            this.update(cx, |this, cx| this.page_read(generation, limit, result, cx))
                .ok();
        }));
        cx.notify();
    }

    pub(in crate::ui::log::view) fn page_read(
        &mut self,
        generation: u64,
        limit: usize,
        result: Result<(Vec<LogCommit>, Vec<FileRevision>), GitError>,
        cx: &mut Context<Self>,
    ) {
        if generation != self.generation {
            return;
        }
        self.loading = false;
        self.quiet_task = None;
        let replace = self.stale.take();
        match result {
            Err(err) => {
                if replace.is_some() {
                    // The error shows in place of the rows, as after any reading.
                    self.commits.clear();
                    self.revisions.clear();
                    self.graph = GraphLayout::new();
                    self.selected.clear();
                    self.cursor = None;
                    self.anchor = None;
                }
                self.error = Some(err.to_string().into());
                self.exhausted = true;
            }
            Ok((commits, revisions)) => {
                let short = match self.scope {
                    LogScope::Lines { .. } => true,
                    _ => commits.len() < limit,
                };
                self.exhausted = short;
                if let Some(stale) = replace {
                    self.replace_rows(commits, revisions, stale.top, cx);
                } else {
                    if self.scope == LogScope::All {
                        self.graph.extend(&commits);
                        self.reach.extend(&commits);
                    }
                    self.commits.extend(commits);
                    self.revisions.extend(revisions);
                }
            }
        }
        // The commits selected before the reading come back.
        if !self.reselect.is_empty() {
            let reselect = std::mem::take(&mut self.reselect);
            for oid in &reselect {
                if let Some(index) = self.commits.iter().position(|commit| commit.oid == *oid) {
                    self.selected.insert(index);
                    self.cursor.get_or_insert(index);
                }
            }
            self.anchor = self.cursor;
        }
        if let Some(oid) = self.pending.clone() {
            match self.commits.iter().position(|commit| commit.oid == oid) {
                Some(index) => {
                    self.pending = None;
                    self.select_only(index, cx);
                }
                None if !self.exhausted => self.load_page(cx),
                None => self.pending = None,
            }
        }
        // Something is always chosen: HEAD when it is on the first page, the newest commit otherwise.
        if self.selected.is_empty() && !self.commits.is_empty() {
            let head = self.head.as_deref();
            let at = self
                .commits
                .iter()
                .take(limit)
                .position(|commit| head == Some(commit.oid.as_str()))
                .unwrap_or(0);
            self.selected.insert(at);
            self.cursor = Some(at);
            self.anchor = Some(at);
        }
        self.selection_changed(cx);
        cx.notify();
    }

    /// The first page of a [`GitLogView::refresh`] replaces the rows that stayed on screen: the
    /// selection, the cursor and the scroll stay on their commits (the selection of a commit that
    /// is gone goes); the commits the rows didn't have unfold. `top` ([`GitLogView::refilter`]):
    /// the view goes to the top.
    pub(in crate::ui::log::view) fn replace_rows(
        &mut self,
        commits: Vec<LogCommit>,
        revisions: Vec<FileRevision>,
        top: bool,
        cx: &gpui::App,
    ) {
        let row_height = self.row_height(cx);
        let old = std::mem::replace(&mut self.commits, commits);
        self.revisions = revisions;
        self.graph = GraphLayout::new();
        if self.scope == LogScope::All {
            self.graph.extend(&self.commits);
            self.read_reach();
        }
        let moved = moved_rows(&old, &self.commits);
        let to = |index: usize| moved.get(index).copied().flatten();
        self.selected = self
            .selected
            .iter()
            .filter_map(|index| to(*index))
            .collect();
        self.cursor = self
            .cursor
            .and_then(to)
            .or_else(|| self.selected.first().copied());
        self.anchor = self.anchor.and_then(to).or(self.cursor);
        // Scrolled down, the view stays on its commits (at the top, the new ones come into it).
        let scroll = self.scroll.0.borrow().base_handle.clone();
        let offset = scroll.offset();
        let scrolled = -f32::from(offset.y);
        if top {
            scroll.set_offset(point(offset.x, px(0.)));
        } else if scrolled > 0. {
            let first = (scrolled / row_height) as usize;
            if let Some((was, is)) = (first..old.len()).find_map(|index| Some((index, to(index)?)))
            {
                let shift = (is as f32 - was as f32) * row_height;
                scroll.set_offset(point(offset.x, offset.y - px(shift)));
            }
        }
        if motion::enabled() {
            let now = Instant::now();
            for (at, oid) in new_commits(&old, &self.commits).into_iter().enumerate() {
                let since = now + motion::stagger(at, ARRIVAL_STEP, ARRIVAL_CAP);
                self.arrivals.insert(oid.to_string(), since);
            }
        }
    }

    /// Which commits are in HEAD's history, again from the first row.
    fn read_reach(&mut self) {
        self.reach = Reach::from_head(self.head.as_deref());
        self.reach.extend(&self.commits);
    }

    /// The hub changed: new refs (a commit, a checkout, a fetch) read the log again.
    pub(in crate::ui::log::view) fn git_changed(&mut self, cx: &mut Context<Self>) {
        let refs = self.git.read(cx).refs(self.repo);
        if self
            .refs_seen
            .as_ref()
            .is_some_and(|seen| Arc::ptr_eq(seen, &refs))
        {
            return;
        }
        let first = self.refs_seen.is_none()
            || self
                .refs_seen
                .as_ref()
                .is_some_and(|r| r.local.is_empty() && r.tags.is_empty());
        self.read_labels(cx);
        if first && !self.commits.is_empty() {
            // The refs were read for the first time: only the labels change.
            cx.notify();
            return;
        }
        self.refresh_task = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(REFRESH_DELAY).await;
            this.update(cx, |this, cx| this.refresh(cx)).ok();
        }));
    }

    /// The labels of commits from the repository's refs, and HEAD.
    pub(in crate::ui::log::view) fn read_labels(&mut self, cx: &mut Context<Self>) {
        let refs = self.git.read(cx).refs(self.repo);
        let labels = commit_labels(&refs);
        self.head = refs.current().map(|branch| branch.oid.clone());
        self.labels = labels;
        self.refs_seen = Some(refs);
        self.read_reach();
        if self.head.is_none() {
            // A detached HEAD: its commit isn't a branch's.
            let read = self
                .git
                .update(cx, |git, cx| git.resolve_rev(self.repo, "HEAD", cx));
            cx.spawn(async move |this, cx| {
                if let Ok(Some(oid)) = read.await {
                    this.update(cx, |this, cx| {
                        this.head = Some(oid);
                        this.read_reach();
                        cx.notify();
                    })
                    .ok();
                }
            })
            .detach();
        }
    }

    /// `git config user.name`, for "me" in the User filter.
    pub(in crate::ui::log::view) fn read_me(&mut self, cx: &mut Context<Self>) {
        let read = self.git.update(cx, |git, cx| {
            git.read(self.repo, cx, log_services::read_user_name)
        });
        cx.spawn(async move |this, cx| {
            if let Ok(name) = read.await {
                let name = name.trim().to_string();
                this.update(cx, |this, _| this.me = (!name.is_empty()).then_some(name))
                    .ok();
            }
        })
        .detach();
    }
}
